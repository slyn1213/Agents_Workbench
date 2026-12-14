//! Read only work metadata from the personal profile and live workspace index.
//! Do not enumerate transcript history, infer approvals or start jobs.
use super::*;

impl Config {
    pub(super) fn buddy_root(&self) -> Option<PathBuf> {
        self.buddy_root
            .clone()
            .or_else(|| dirs::home_dir().map(|p| p.join(".workbuddy")))
    }
    pub(super) fn harness_root(&self) -> Option<PathBuf> {
        self.harness_root
            .clone()
            .or_else(|| {
                std::env::var_os("DSH_HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
            })
            .or_else(|| dirs::home_dir().map(|p| p.join(".dsh")))
    }
}
pub(super) fn loose_thread(item: &Item) -> bool {
    [
        ("Codex", "codex:thread:"),
        ("Antigravity", "ag:thread:"),
        ("WorkBuddy", "buddy:thread:"),
        ("DeepSeek Harness", "dsh:thread:"),
    ]
    .iter()
    .any(|(name, prefix)| item.platform == *name && item.id.starts_with(prefix))
}
pub(super) fn component(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 150
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
fn read_json(root: &Path, path: &Path) -> Result<Value> {
    let file = checked_path(&path_entry(
        "",
        "",
        "source",
        path.to_owned(),
        root.to_owned(),
    ))
    .context("工作记录不在登记目录内")?;
    anyhow::ensure!(
        file.metadata()?.len() <= 32_000_000,
        "工作记录过大，请检查来源"
    );
    serde_json::from_reader(File::open(file)?).context("工作记录格式暂不支持")
}
fn session(
    platform: &str,
    id: String,
    title: String,
    updated: Option<i64>,
    cwd: Option<PathBuf>,
) -> Item {
    let mut entries = vec![];
    if let Some(path) = cwd.filter(|p| {
        p.is_absolute()
            && p.to_str()
                .is_some_and(|v| v.as_bytes().get(1) == Some(&b':'))
            && p.is_dir()
    }) {
        entries.push(path_entry(
            format!("{id}:dir"),
            "打开工作目录",
            "folder",
            path.clone(),
            path,
        ));
    }
    Item {
        work_id: id.clone(),
        id,
        project: title.clone(),
        source_title: title.clone(),
        title,
        updated,
        platform: platform.into(),
        category: "review".into(),
        owner: Some(platform.into()),
        tags: vec!["会话".into()],
        entries,
        ..Default::default()
    }
}
fn schedule(platform: &str, id: String, title: String, updated: Option<i64>, s: Schedule) -> Item {
    let mut row = session(platform, id, title, updated, None);
    row.tags = vec!["定时".into()];
    row.schedule = Some(s);
    row
}
fn steps(root: &Path, id: &str) -> Result<Vec<Value>> {
    let dir = root.join("tasks").join(id);
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut rows = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|v| v.to_str()) != Some("json") {
            continue;
        }
        let t = read_json(&root.join("tasks"), &path)?;
        let Some(title) = t["subject"].as_str() else {
            continue;
        };
        let status = match t["status"].as_str() {
            Some("completed") => "已完成",
            Some("pending") => "待开始",
            Some("in_progress") => "进行中",
            Some("cancelled") => "已取消",
            _ => "状态待核",
        };
        rows.push((
            path.file_stem()
                .and_then(|s| s.to_str()?.parse::<u64>().ok())
                .unwrap_or(u64::MAX),
            json!({"title":title,"status":status}),
        ));
    }
    rows.sort_by_key(|r| r.0);
    Ok(rows.into_iter().map(|r| r.1).collect())
}
pub(super) fn buddy(cfg: &Config) -> Result<Vec<Item>> {
    let root = cfg.buddy_root().context("未找到 WorkBuddy 数据目录")?;
    let db = source_db(&root.join("workbuddy.db"))?;
    let tx = db.unchecked_transaction()?;
    let mut users=tx.prepare("SELECT DISTINCT user_id FROM sessions WHERE deleted_at IS NULL UNION SELECT DISTINCT owner_user_id FROM automations WHERE deleted_at IS NULL AND owner_status='confirmed'")?;
    let owners = users
        .query_map([], |row| row.get::<_, Option<String>>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .filter(|id| component(id) && root.join(format!("user-{id}-personal")).is_dir())
        .collect::<Vec<_>>();
    let [owner] = owners.as_slice() else {
        bail!("无法唯一确定 WorkBuddy 个人工作区，请核对数据目录")
    };
    let unread = if tx.table_exists(None, "sessions")?
        && tx.prepare("SELECT unread FROM sessions LIMIT 0").is_ok()
    {
        "unread"
    } else {
        "NULL"
    };
    let mut q=tx.prepare(&format!("SELECT id,COALESCE(NULLIF(custom_title,''),NULLIF(title,''),'未命名会话'),status,COALESCE(last_activity_at,updated_at),cwd,{unread} FROM sessions WHERE user_id=? AND deleted_at IS NULL AND COALESCE(is_background_automation,0)=0 AND (visibility IS NULL OR visibility='PRIVATE') AND group_id IS NULL"))?;
    let mut result = Vec::new();
    let mut rows = q.query([owner])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        anyhow::ensure!(component(&id), "会话编号异常");
        let mut item = session(
            "WorkBuddy",
            format!("buddy:thread:{id}"),
            r.get(1)?,
            r.get(3)?,
            r.get::<_, Option<String>>(4)?.map(PathBuf::from),
        );
        item.steps = steps(&root, &id)?;
        item.signals.unread = r.get::<_, Option<i64>>(5)?.map(|v| v != 0);
        item.signals.running = r.get::<_, String>(2)? == "active"
            && item.steps.iter().any(|s| s["status"] == "进行中");
        let status = match r.get::<_, String>(2)?.as_str() {
            "completed" => "会话已结束",
            "active" => "会话已开启",
            "error" => "会话出错",
            _ => "会话状态待核",
        };
        let done = item
            .steps
            .iter()
            .filter(|s| s["status"] == "已完成")
            .count();
        item.progress = Some(if item.steps.is_empty() {
            status.into()
        } else {
            format!("{status} · 已完成 {done} / {} 步", item.steps.len())
        });
        item.evidence = Some("WorkBuddy 会话与任务记录".into());
        item.progress_time = item.updated;
        result.push(item);
    }
    let mut live = if tx.table_exists(None, "automation_runtime_state")? {
        tx.prepare("SELECT running FROM automation_runtime_state WHERE automation_id=?")
            .ok()
    } else {
        None
    };
    let mut q=tx.prepare("SELECT id,name,status,rrule,prompt,CAST(last_run_at AS INTEGER),CAST(next_run_at AS INTEGER),updated_at FROM automations WHERE owner_user_id=? AND owner_status='confirmed' AND deleted_at IS NULL")?;
    let mut rows = q.query([owner])?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let last: Option<i64> = r.get(5)?;
        let outcome=tx.query_row("SELECT result_success FROM automation_runs WHERE automation_id=? AND created_at>=? ORDER BY created_at DESC LIMIT 1",params![id,last],|row|row.get::<_,Option<i64>>(0)).optional()?.flatten();
        let status = match r.get::<_, String>(2)?.as_str() {
            "ACTIVE" => "排期已启用",
            "PAUSED" => "已暂停",
            _ => "状态待核",
        };
        let mut job = schedule(
            "WorkBuddy",
            format!("buddy:schedule:{id}"),
            r.get(1)?,
            r.get(7)?,
            Schedule {
                status: status.into(),
                rule: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                prompt: r.get(4)?,
                last,
                next: r.get(6)?,
                execution: match outcome {
                    Some(1) => Some("运行成功".into()),
                    Some(0) => Some("运行失败".into()),
                    _ => None,
                },
                target: None,
                timezone: None,
            },
        );
        if let Some(statement) = live.as_mut() {
            job.signals.running = statement
                .query_row([&id], |r| r.get::<_, bool>(0))
                .optional()?
                .unwrap_or(false);
        }
        result.push(job);
    }
    Ok(result)
}

fn millis(t: &Value) -> Option<i64> {
    t.as_i64().or_else(|| {
        chrono::DateTime::parse_from_rfc3339(t.as_str()?)
            .ok()
            .map(|d| d.timestamp_millis())
    })
}
pub(super) fn harness(cfg: &Config) -> Result<Vec<Item>> {
    let root = cfg
        .harness_root()
        .context("未找到 DeepSeek Harness 数据目录")?
        .join("storages");
    let ws = read_json(&root, &root.join("workspace.json"))?;
    let spaces = ws["tables"]["workspaces"]
        .as_object()
        .context("工作区索引缺失")?;
    let archived = array(&ws["global"], "archivedSessionIds")?
        .iter()
        .filter_map(Value::as_str)
        .collect::<BTreeSet<_>>();
    let mut seen = BTreeSet::new();
    let mut result = vec![];
    for key in array(&ws["global"], "workspaceIds")? {
        let space = spaces
            .get(key.as_str().context("工作区编号无效")?)
            .context("工作区尚未同步")?;
        for value in array(space, "sessionIds")? {
            let id = value
                .as_str()
                .filter(|v| component(v))
                .context("会话编号异常")?;
            if archived.contains(id) || !seen.insert(id) {
                continue;
            }
            let cache = root
                .join("session_projcache/sessions")
                .join(format!("{id}.json"));
            let data =
                read_json(&root, &cache).context("工作区中的会话索引暂时不完整，请稍后刷新")?;
            let rows = &data["record"]["rows"];
            let meta = &rows["sessionListMetadata"]["val"];
            if meta["blank"] == true || rows["subagent"]["val"].get("parentSessionId").is_some() {
                continue;
            }
            let title = rows["title"]["val"]
                .as_str()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or("未命名会话");
            let mut item = session(
                "DeepSeek Harness",
                format!("dsh:thread:{id}"),
                title.into(),
                millis(&meta["lastPromptAt"]),
                space["path"].as_str().map(PathBuf::from),
            );
            if let Some(turns) = rows["sessionStats"]["val"]["turns"].as_u64() {
                item.turns = Some(turns);
                item.progress = Some(format!("已记录 {turns} 轮对话"));
            }
            item.signals.running = rows["turnBoundary"]["val"]["openTurnStartSeq"].is_number()
                && !rows["sessionStats"]["val"]["openStep"].is_null();
            item.evidence = Some("DeepSeek Harness 工作区".into());
            item.progress_time = item.updated;
            result.push(item);
        }
    }
    let config = root.join("schedule.json");
    if !config.exists() {
        return Ok(result);
    }
    let tasks = read_json(&root, &config)?;
    for (id, v) in tasks["tables"]["tasks"]
        .as_object()
        .context("定时任务索引缺失")?
    {
        let spec = &v["record"];
        let status = match v["status"].as_str() {
            Some("ended") => "已结束",
            Some("paused") => "已暂停",
            Some("active") => "排期已启用",
            Some("cancelled") => "已取消",
            _ => "状态待核",
        };
        let next = if status == "排期已启用" {
            millis(&v["nextRunAt"])
        } else {
            None
        };
        let delivered = millis(&v["lastDelivery"]["deliveredAt"]);
        let mut item = schedule(
            "DeepSeek Harness",
            format!("dsh:schedule:{id}"),
            required(spec, "title")?.into(),
            millis(&v["updatedAt"]),
            Schedule {
                status: status.into(),
                prompt: spec["prompt"].as_str().map(str::to_owned),
                rule: spec["rrule"].as_str().unwrap_or_default().into(),
                target: None,
                timezone: None,
                last: None,
                next,
                execution: None,
            },
        );
        item.delivered = delivered;
        if delivered.is_some() {
            item.evidence = Some("仅有投递记录，未确认执行结果".into());
            item.progress = Some("已投递，执行结果待核".into());
            item.progress_time = delivered;
        }
        result.push(item);
    }
    Ok(result)
}
