//! Loopback-only workflow intake. This is deliberately independent from the
//! upstream SessionView command server: no generic IPC, file or chat access.
use super::*;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path as Param, State},
    http::{HeaderMap, StatusCode as Code},
    routing::get,
};
use sha2::{Digest, Sha256};
use std::sync::Arc;
fn port(db: &Connection) -> Result<u16> {
    Ok(db.query_row("SELECT port FROM wb_port WHERE id=1", [], |r| r.get(0))?)
}

pub(super) fn init(db: &Connection) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS wb_port(id INTEGER PRIMARY KEY,port INTEGER);
      CREATE TABLE IF NOT EXISTS wb_reports(agent TEXT NOT NULL,ext TEXT NOT NULL,rev INTEGER NOT NULL,body TEXT NOT NULL,PRIMARY KEY(agent,ext));")?;
    let legacy:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='wb_agents' AND sql LIKE '%name TEXT UNIQUE%')",[],|r|r.get(0))?;
    if legacy {
        tx.execute_batch("ALTER TABLE wb_agents RENAME TO wb_old_agents;")?;
    }
    tx.execute_batch("CREATE TABLE IF NOT EXISTS wb_agents(id TEXT PRIMARY KEY,name TEXT NOT NULL,digest TEXT UNIQUE NOT NULL,created INTEGER);
      INSERT OR IGNORE INTO wb_port VALUES(1,47821);")?;
    if legacy {
        tx.execute_batch("INSERT INTO wb_agents(id,name,digest) SELECT id,name,digest FROM wb_old_agents;
        UPDATE wb_port SET port=37861 WHERE EXISTS(SELECT 1 FROM wb_agents);DROP TABLE wb_old_agents;")?;
    }
    tx.commit()?;
    Ok(())
}
fn hash(key: &str) -> String {
    base16ct::lower::encode_string(&Sha256::digest(key.as_bytes()))
}
fn clean(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    project_id: String,
    project: String,
    title: String,
    status: String,
    revision: i64,
    #[serde(default)]
    summary: String,
}
fn valid(r: &Report) -> bool {
    identifier(&r.project_id)
        && clean(&r.project, 80)
        && clean(&r.title, 140)
        && r.revision > 0
        && r.revision <= 9_007_199_254_740_991
        && (r.summary.is_empty() || clean(&r.summary, 1000))
        && matches!(
            r.status.as_str(),
            "queued"
                | "running"
                | "needs_review"
                | "blocked"
                | "completed"
                | "failed"
                | "cancelled"
        )
}
fn refresh_count(db: &Connection) -> Result<()> {
    db.execute("INSERT OR IGNORE INTO sources(id) VALUES('Agent API')", [])?;
    db.execute("UPDATE sources SET count=(SELECT count(*) FROM items WHERE source='Agent API'),last_success=MAX(COALESCE(last_success,0)+1,?) WHERE id='Agent API'",[chrono::Utc::now().timestamp_millis()])?;
    Ok(())
}
impl Workbench {
    pub fn agents(&self) -> Result<Value> {
        let address = self
            .api_address
            .lock()
            .map_err(|_| anyhow!("接口暂不可用"))?
            .clone();
        let db = self.db()?;
        let mut stmt=db.prepare("SELECT id,name,created,(SELECT count(*) FROM wb_reports WHERE agent=wb_agents.id),(SELECT count(distinct json_extract(body,'$.project_id')) FROM wb_reports WHERE agent=wb_agents.id),(SELECT max(json_extract(data,'$.updated')) FROM items WHERE instr(items.id,'api:'||wb_agents.id||':')=1) FROM wb_agents ORDER BY rowid DESC")?;
        let list=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"created":r.get::<_,Option<i64>>(2)?,"count":r.get::<_,i64>(3)?,"projects":r.get::<_,i64>(4)?,"last":r.get::<_,Option<i64>>(5)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let port = port(&db)?;
        let conflict =
            address.is_none() && std::net::TcpListener::bind(("127.0.0.1", port)).is_err();
        Ok(
            json!({"agents":list,"address":address,"port":port,"problem":if conflict{Some("PORT_IN_USE")}else if address.is_none()&&!list.is_empty(){Some("STOPPED")}else{None},"endpoint":format!("http://127.0.0.1:{port}/v1/workflows")}),
        )
    }
    pub fn change_api_port(self: &Arc<Self>, port: u16) -> Result<Value> {
        anyhow::ensure!(port == 0 || port >= 1024, "请输入 1024 至 65535 的端口号");
        listen(self, Some(port))?;
        self.agents()
    }
    pub fn issue(self: &Arc<Self>, name: &str) -> Result<String> {
        let name = name.trim();
        anyhow::ensure!(clean(name, 48), "请输入 1 到 48 个字的名称");
        listen(self, None)?;
        let mut bytes = [0u8; 48];
        getrandom::fill(&mut bytes).map_err(|_| anyhow!("无法生成密钥"))?;
        let key = format!("swb_local_{}", base16ct::lower::encode_string(&bytes[..32]));
        let id = base16ct::lower::encode_string(&bytes[32..]);
        let db = self.db()?;
        db.execute(
            "INSERT INTO wb_agents VALUES(?,?,?,?)",
            params![id, name, hash(&key), chrono::Utc::now().timestamp_millis()],
        )
        .context("密钥保存失败，请重试")?;
        Ok(key)
    }
    pub fn revoke(&self, id: &str) -> Result<()> {
        anyhow::ensure!(identifier(id), "无效编号");
        let mut db = self.db()?;
        let tx = db.transaction()?;
        anyhow::ensure!(
            tx.execute("DELETE FROM wb_agents WHERE id=?", [id])? == 1,
            "接入已撤销"
        );
        let prefix = format!("api:{id}:");
        tx.execute("DELETE FROM file_reviews WHERE entry_id IN (SELECT 'artifact:' || id FROM work_files WHERE instr(source_id,?)=1)",[&prefix])?;
        tx.execute(
            "DELETE FROM work_files WHERE instr(source_id,?)=1",
            [&prefix],
        )?;
        tx.execute(
            "DELETE FROM bindings WHERE instr(id,?)=1 OR instr(work_id,?)=1",
            params![prefix, prefix],
        )?;
        tx.execute("DELETE FROM edits WHERE instr(id,?)=1", [&prefix])?;
        tx.execute("DELETE FROM review_items WHERE instr(id,?)=1", [&prefix])?;
        tx.execute("DELETE FROM review_history WHERE instr(id,?)=1", [&prefix])?;
        tx.execute("DELETE FROM wb_reports WHERE agent=?", [id])?;
        tx.execute(
            "DELETE FROM items WHERE source='Agent API' AND instr(id,?)=1",
            [format!("api:{id}:")],
        )?;
        refresh_count(&tx)?;
        tx.execute("DELETE FROM sources WHERE id='Agent API' AND count=0", [])?;
        tx.commit()?;
        Ok(())
    }
    fn exchange(&self, key: &str, ext: &str, input: Option<Report>) -> Result<Value, Code> {
        let mut db = self.db().map_err(|_| Code::SERVICE_UNAVAILABLE)?;
        let tx = db.transaction().map_err(|_| Code::SERVICE_UNAVAILABLE)?;
        let (agent, name): (String, String) = tx
            .query_row(
                "SELECT id,name FROM wb_agents WHERE digest=?",
                [hash(key)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| Code::UNAUTHORIZED)?;
        if !identifier(ext) {
            return Err(Code::BAD_REQUEST);
        }
        let old: Option<(i64, String)> = tx
            .query_row(
                "SELECT rev,body FROM wb_reports WHERE agent=? AND ext=?",
                params![agent, ext],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|_| Code::SERVICE_UNAVAILABLE)?;
        let Some(report) = input else {
            return serde_json::from_str(&old.ok_or(Code::NOT_FOUND)?.1)
                .map_err(|_| Code::INTERNAL_SERVER_ERROR);
        };
        if !valid(&report) {
            return Err(Code::UNPROCESSABLE_ENTITY);
        }
        let body = serde_json::to_string(&report).map_err(|_| Code::BAD_REQUEST)?;
        if let Some((rev, previous)) = old {
            if body == previous {
                return Ok(json!({"id":ext,"revision":rev,"changed":false}));
            }
            let parsed: Report =
                serde_json::from_str(&previous).map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
            if report.revision <= rev || parsed.project_id != report.project_id {
                return Err(Code::CONFLICT);
            }
        } else if tx
            .query_row(
                "SELECT count(*) FROM wb_reports WHERE agent=?",
                [&agent],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|_| Code::SERVICE_UNAVAILABLE)?
            >= 1000
        {
            return Err(Code::TOO_MANY_REQUESTS);
        }
        let id = format!("api:{agent}:{ext}");
        let state = match report.status.as_str() {
            "queued" => "排队中",
            "running" => "进行中",
            "needs_review" => "等你核对",
            "completed" => "已完成",
            "blocked" => "遇到阻碍",
            "failed" => "执行失败",
            _ => "已取消",
        };
        let now = chrono::Utc::now().timestamp_millis();
        let proof = format!("{name} 上报 · 第 {} 版 · {ext}", report.revision);
        let action = (report.status == "needs_review").then(|| Action {
            title: report.title.clone(),
            owner: OWNER.into(),
            open: true,
            waiting: Some(name.clone()),
            evidence: proof.clone(),
            ..Default::default()
        });
        let mut progress = format!("{name} 报告{state} · {}", report.title);
        if !report.summary.is_empty() {
            progress.push_str(" · ");
            progress.push_str(&report.summary);
        }
        let feedback=(report.status=="needs_review").then(||json!({"id":id,"digest":hash(&body),"title":report.title,"owner":OWNER,"action":"查看反馈","platform":"Agent API","agent":name,"note":report.summary,"version":format!("第 {} 版", report.revision),"available":true}));
        let item = Item {
            feedback,
            platform: "Agent API".into(),
            id: id.clone(),
            work_id: id.clone(),
            project_key: Some(format!("external/{agent}/{}", report.project_id)),
            project: report.project,
            title: report.title.clone(),
            source_title: report.title,
            owner: Some(name),
            category: "review".into(),
            tags: vec!["外部工作流".into(), state.into()],
            action,
            progress: Some(progress),
            evidence: Some(proof),
            updated: Some(now),
            progress_time: Some(now),
            ..Default::default()
        };
        let store = || -> Result<()> {
            tx.execute(
                "INSERT OR REPLACE INTO wb_reports VALUES(?,?,?,?)",
                params![agent, ext, report.revision, body],
            )?;
            tx.execute(
                "INSERT OR REPLACE INTO items VALUES(?,'Agent API',?)",
                params![id, serde_json::to_string(&item)?],
            )?;
            refresh_count(&tx)?;
            tx.commit()?;
            Ok(())
        };
        store().map_err(|_| Code::SERVICE_UNAVAILABLE)?;
        Ok(json!({"id":ext,"revision":report.revision,"changed":true}))
    }
}
fn key<'a>(store: &Workbench, h: &'a HeaderMap) -> Result<&'a str, Code> {
    if h.contains_key("origin")
        || h.contains_key("sec-fetch-site")
        || h.get("host").and_then(|v| v.to_str().ok())
            != store
                .api_address
                .lock()
                .map_err(|_| Code::SERVICE_UNAVAILABLE)?
                .as_deref()
        || !h.contains_key("host")
    {
        return Err(Code::FORBIDDEN);
    }
    h.get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|s| {
            (s.len() == 74 && s.starts_with("swb_local_"))
                || (s.len() == 67 && s.starts_with("wm_"))
        })
        .ok_or(Code::UNAUTHORIZED)
}
async fn read(
    State(store): State<Arc<Workbench>>,
    Param(id): Param<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, Code> {
    store.exchange(key(&store, &headers)?, &id, None).map(Json)
}
async fn write(
    State(store): State<Arc<Workbench>>,
    Param(id): Param<String>,
    headers: HeaderMap,
    Json(report): Json<Report>,
) -> Result<Json<Value>, Code> {
    store
        .exchange(key(&store, &headers)?, &id, Some(report))
        .map(Json)
}
pub(crate) fn start(store: &Arc<Workbench>) {
    if let Ok(info) = store.agents()
        && info["agents"].as_array().is_some_and(|a| !a.is_empty())
        && let Err(e) = listen(store, None)
    {
        log::warn!("Agent API unavailable: {e}");
    }
}
fn listen(store: &Arc<Workbench>, requested: Option<u16>) -> Result<()> {
    let mut guard = store
        .api_address
        .lock()
        .map_err(|_| anyhow!("接口暂不可用"))?;
    if guard.is_some() {
        anyhow::ensure!(
            requested.is_none(),
            "服务已在监听，切换端口前请先退出并重启工作台"
        );
        return Ok(());
    }
    let db = store.db()?;
    let current = port(&db)?;
    let socket = if requested == Some(0) {
        std::net::TcpListener::bind(("127.0.0.1", current.saturating_add(1)))
            .or_else(|_| std::net::TcpListener::bind(("127.0.0.1", 0)))?
    } else {
        std::net::TcpListener::bind(("127.0.0.1", requested.unwrap_or(current)))
            .context("PORT_IN_USE · 端口占用，请切换到可用端口")?
    };
    let address = socket.local_addr()?;
    db.execute("UPDATE wb_port SET port=? WHERE id=1", [address.port()])?;
    drop(db);
    socket.set_nonblocking(true)?;
    let server = Arc::clone(store);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    std::thread::Builder::new()
        .name("agent-intake".into())
        .spawn(move || {
            let result = runtime.block_on(async {
                let listener = tokio::net::TcpListener::from_std(socket)?;
                let app = Router::new()
                    .route("/v1/workflows/{id}", get(read).put(write))
                    .layer(DefaultBodyLimit::max(16 * 1024))
                    .with_state(Arc::clone(&server));
                axum::serve(listener, app).await
            });
            if let Ok(mut state) = server.api_address.lock() {
                *state = None;
            }
            if let Err(err) = result {
                log::warn!("Agent API stopped: {err}");
            }
        })?;
    *guard = Some(address.to_string());
    Ok(())
}
