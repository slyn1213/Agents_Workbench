//! Project the desktop summary index into one work item per top-level conversation.
use super::*;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Conversation {
    pub id: String,
    parent: Option<String>,
    title: String,
    agent: Option<String>,
    updated: Option<i64>,
    preview: Option<String>,
    steps: Option<u64>,
    state: String,
    #[serde(default)]
    children: Vec<Conversation>,
}

impl Conversation {
    pub(super) fn running(&self) -> bool {
        self.state == "运行中" || self.children.iter().any(Self::running)
    }

    fn status(&self) -> String {
        let mut parts = vec![self.state.clone()];
        if let Some(n) = self.steps {
            parts.push(format!("已记录 {n} 步"))
        }
        if !self.children.is_empty() {
            parts.push(format!("{} 个子会话", self.children.len()))
        }
        parts.join(" · ")
    }
    fn display_title(&self) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        if let Some(agent) = &self.agent {
            return agent.clone();
        }
        if let Some(preview) = &self.preview {
            return preview
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(70)
                .collect();
        }
        format!(
            "未命名会话 #{}",
            self.id.chars().take(8).collect::<String>()
        )
    }
    pub(super) fn matches(&self, q: &str) -> bool {
        [&self.id, &self.title]
            .into_iter()
            .chain(self.agent.iter())
            .chain(self.preview.iter())
            .any(|v| v.to_lowercase().contains(q))
            || self.children.iter().any(|c| c.matches(q))
    }
    pub(super) fn document(&self, item: &Item) -> Value {
        let children=self.children.iter().map(|c|{
            let folder_id=format!("ag:child:{}:folder",c.id);
            json!({"id":c.id,"title":c.display_title(),"updated":c.updated,"status":c.status(),"preview":c.preview,
                "folder":item.entries.iter().find(|e|e.id==folder_id).map(public_entry)})
        }).collect::<Vec<_>>();
        json!({"kind":"document","title":self.display_title(),"text":self.preview.as_deref().unwrap_or("本机没有这条会话的摘要，请打开目录或回到 Antigravity 查看。"),
        "conversation":{"id":self.id,"status":self.status(),"updated":self.updated,"children":children}})
    }
}

fn compact(s: Option<String>) -> Option<String> {
    s.map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
}
fn timestamp(s: Option<String>) -> Option<i64> {
    let text = s?;
    chrono::DateTime::parse_from_rfc3339(&text.replacen(' ', "T", 1))
        .ok()
        .map(|t| t.timestamp_millis())
}

fn index(db: &Connection) -> Result<BTreeMap<String, Conversation>> {
    // Older desktop builds do not write the optional metadata.
    let columns = db
        .prepare("PRAGMA table_info(conversation_summaries)")?
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<BTreeSet<_>>>()?;
    let optional = [
        "parent_conversation_id",
        "preview",
        "step_count",
        "status",
        "agent_name",
        "killed",
        "nesting_depth",
    ]
    .map(|name| if columns.contains(name) { name } else { "NULL" })
    .join(",");
    let mut stmt = db.prepare(&format!(
        "SELECT conversation_id,title,last_modified_time,{optional} FROM conversation_summaries"
    ))?;
    let mut rows = stmt.query([])?;
    let mut all = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        anyhow::ensure!(local_agents::component(&id), "Antigravity 会话编号异常");
        let parent = compact(row.get(3)?);
        anyhow::ensure!(
            parent.is_some() || row.get::<_, Option<i64>>(9)?.unwrap_or_default() == 0,
            "子会话缺少父编号"
        );
        let status: Option<String> = row.get(6)?;
        let state = if row.get::<_, Option<bool>>(8)?.unwrap_or(false) {
            "已中止"
        } else {
            match status.as_deref() {
                Some("CASCADE_RUN_STATUS_RUNNING") => "运行中",
                Some("CASCADE_RUN_STATUS_IDLE") => "当前空闲",
                Some("CASCADE_RUN_STATUS_ERROR") => "运行出错",
                _ => "状态未明确",
            }
        };
        let session = Conversation {
            id: id.clone(),
            parent,
            title: compact(row.get(1)?).unwrap_or_default(),
            updated: timestamp(row.get(2)?),
            preview: compact(row.get(4)?),
            steps: row
                .get::<_, Option<i64>>(5)?
                .and_then(|v| v.try_into().ok()),
            state: state.into(),
            agent: compact(row.get(7)?),
            children: vec![],
        };
        anyhow::ensure!(
            all.insert(id, session).is_none(),
            "Antigravity 会话编号重复"
        );
    }
    Ok(all)
}

pub(super) fn load(cfg: &Config) -> Result<Vec<Item>> {
    let root = cfg
        .antigravity_root
        .as_deref()
        .context("Antigravity 根目录未登记")?;
    let db = source_db(&root.join("conversation_summaries.db"))?;
    let mut all = index(&db)?;
    // Resolve parents before draining any children. An incomplete or cyclic snapshot
    // must not replace a healthy local index or turn child tasks into new projects.
    let mut links = Vec::new();
    for (id, conversation) in &all {
        if conversation.parent.is_none() {
            continue;
        }
        let mut seen = BTreeSet::new();
        let mut top = conversation;
        while let Some(parent) = &top.parent {
            anyhow::ensure!(seen.insert(parent), "Antigravity 父子关系异常");
            top = all.get(parent).context("Antigravity 父会话暂不可读")?;
        }
        links.push((id.clone(), top.id.clone()));
    }
    for (child, parent) in links {
        let child = all.remove(&child).context("子会话已移动")?;
        all.get_mut(&parent)
            .context("主会话已移动")?
            .children
            .push(child);
    }
    let brain = root.join("brain");
    let mut result = Vec::with_capacity(all.len());
    for (id, mut session) in all {
        session
            .children
            .sort_by_key(|c| std::cmp::Reverse(c.updated));

        let key = thread_key(&id);
        let entry_key = key.as_str();

        let folder = brain.join(&id);
        let mut entries = vec![
            client_entry(entry_key, "Antigravity", "回到 Antigravity 原对话"),
            path_entry(
                format!("{key}:folder"),
                "打开 Antigravity 本地目录",
                "folder",
                folder,
                brain.clone(),
            ),
        ];
        for child in &session.children {
            entries.push(path_entry(
                format!("ag:child:{}:folder", child.id),
                &format!("子会话目录 · {}", child.display_title()),
                "folder",
                brain.join(&child.id),
                brain.clone(),
            ));
        }
        let updated = std::cmp::max(
            session.updated,
            session.children.first().and_then(|c| c.updated),
        );
        let title = session.display_title();
        let mut progress = session.status();
        if updated > session.updated {
            progress.push_str(" · 子会话有更新")
        }
        if let Some(text) = &session.preview {
            progress.push_str(" · ");
            progress.extend(text.chars().take(120))
        }
        result.push(Item {
            id: key.clone(),
            work_id: key,
            platform: "Antigravity".into(),
            project: title.clone(),
            project_key: None,
            title: title.clone(),
            source_title: title,
            updated,
            category: "review".into(),
            tags: vec!["桌面对话".into()],
            progress: Some(progress),
            progress_time: updated,
            evidence: Some("Antigravity 本机会话摘要".into()),
            owner: session.agent.clone(),
            entries,
            ag: Some(session),
            ..Item::default()
        });
    }
    Ok(result)
}

fn thread_key(id: &str) -> String {
    format!("ag:thread:{id}")
}

fn destination<'a>(cfg: &Config, item: &'a Item) -> Result<&'a str> {
    let id = item
        .ag
        .as_ref()
        .context("未绑定 Antigravity 会话，请刷新来源")?
        .id
        .as_str();
    anyhow::ensure!(
        item.platform == "Antigravity" && valid_thread_id(id) && item.id == thread_key(id),
        "Antigravity 会话编号不匹配"
    );
    let root = cfg
        .antigravity_root
        .as_deref()
        .context("Antigravity 根目录未登记")?;
    let db = source_db(&root.join("conversation_summaries.db"))?;
    anyhow::ensure!(
        index(&db)?.get(id).is_some_and(|c| c.parent.is_none()),
        "原会话已移除或归属已变，请刷新 Antigravity 来源"
    );
    Ok(id)
}

pub(super) fn open(cfg: &Config, item: &Item) -> Result<Value> {
    let target = destination(cfg, item)?;
    let message = chat_navigation::open_antigravity(target)?;
    Ok(json!({"kind":"navigation","message":message}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (tempfile::TempDir, Workbench, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let db = Connection::open(dir.path().join("conversation_summaries.db")).unwrap();
        db.execute_batch("CREATE TABLE conversation_summaries(conversation_id TEXT PRIMARY KEY,title TEXT,last_modified_time TEXT,parent_conversation_id TEXT,step_count INTEGER,status TEXT,preview TEXT,agent_name TEXT);
        INSERT INTO conversation_summaries VALUES
        ('a','first','2026-12-09 01:00:00.0123456+00:00',NULL,7,'CASCADE_RUN_STATUS_IDLE','first preview',NULL),
        ('b','','2026-12-10 00:00:00+00:00',NULL,0,'CASCADE_RUN_STATUS_RUNNING','second preview',NULL),
        ('c','','2026-12-11 00:00:00+00:00','a',4,NULL,'child marker','worker'),
        ('d','nested','2026-12-12 00:00:00+00:00','c',NULL,NULL,NULL,NULL);").unwrap();
        let wb = Workbench::new(dir.path()).unwrap();
        fs::write(
            &wb.config_path,
            serde_json::to_vec(&Config {
                antigravity_root: Some(dir.path().to_path_buf()),
                ..Config::default()
            })
            .unwrap(),
        )
        .unwrap();
        wb.refresh("Antigravity").unwrap();
        (dir, wb, db)
    }
    fn page(wb: &Workbench, view: &str, q: &str) -> Value {
        let filters = Filters {
            view: view.into(),
            platforms: vec!["Antigravity".into()],
            owner: String::new(),
            tag: String::new(),
            category: None,
        };
        wb.projects(q, &filters, 0).unwrap()
    }
    #[test]
    fn jump_checks_current_identity_even_when_titles_repeat() {
        let (_dir, wb, db) = setup();
        let cfg = wb.config().unwrap();
        let id = "00000000-0000-0000-0000-000000000123";
        db.execute(
            "INSERT INTO conversation_summaries(conversation_id,title) VALUES(?,'first')",
            [id],
        )
        .unwrap();
        wb.refresh("Antigravity").unwrap();
        let mut item = load(&cfg)
            .unwrap()
            .into_iter()
            .find(|i| i.id == thread_key(id))
            .unwrap();
        assert_eq!(destination(&cfg, &item).unwrap(), id);
        item.id = thread_key("a");
        assert!(destination(&cfg, &item).is_err());
        item.id = thread_key(id);
        db.execute(
            "UPDATE conversation_summaries SET parent_conversation_id='a' WHERE conversation_id=?",
            [id],
        )
        .unwrap();
        assert!(destination(&cfg, &item).is_err());
        db.execute(
            "DELETE FROM conversation_summaries WHERE conversation_id=?",
            [id],
        )
        .unwrap();
        assert!(destination(&cfg, &item).is_err());
        assert!(wb.open("recent/launch/ag:thread:a", false).is_err());
        wb.scope("Antigravity", false).unwrap();
        assert!(
            wb.open(&format!("recent/launch/{}", item.id), false)
                .is_err()
        );
        assert_eq!(
            wb.open(&item.entries[0].id, false).unwrap()["kind"],
            "forbidden"
        );
    }
    #[test]
    fn only_roots_rank_and_children_are_searchable() {
        let (_dir, wb, _db) = setup();
        assert_eq!(wb.health().unwrap()[2]["childCount"], 2);
        for view in ["recent", "workflows", "unsorted"] {
            let result = page(&wb, view, "");
            assert_eq!(result["total"], 2);
            assert_eq!(result["rows"][0]["id"], "ag:thread:a");
            assert_eq!(result["rows"][0]["title"], "first");
            assert_eq!(page(&wb, view, "child marker")["total"], 1);
        }
        assert_eq!(page(&wb, "all", "")["total"], 0);
        let first = wb.open("recent/preview/ag:thread:a", false).unwrap();
        assert_eq!(first["text"], "first preview");
        assert_eq!(first["conversation"]["children"][0]["title"], "nested");
        assert_eq!(first["conversation"]["children"][1]["title"], "worker");
        assert_eq!(
            wb.open("recent/preview/ag:thread:b", false).unwrap()["text"],
            "second preview"
        );
        assert!(wb.open("recent/preview/ag:thread:c", false).is_err());
    }

    #[test]
    fn refresh_replaces_rows_and_revocation_clears_children() {
        let (_dir, wb, db) = setup();
        db.execute_batch("DELETE FROM conversation_summaries WHERE conversation_id='b'; UPDATE conversation_summaries SET preview='revised' WHERE conversation_id='a';").unwrap();
        wb.refresh("Antigravity").unwrap();
        assert_eq!(page(&wb, "recent", "")["total"], 1);
        assert_eq!(
            wb.open("recent/preview/ag:thread:a", false).unwrap()["text"],
            "revised"
        );
        wb.scope("Antigravity", false).unwrap();
        assert_eq!(page(&wb, "recent", "marker")["total"], 0);
        assert!(wb.open("recent/preview/ag:thread:a", false).is_err());
    }
    #[test]
    fn malformed_or_cyclic_source_keeps_last_snapshot() {
        let (_dir, wb, db) = setup();
        for sql in [
            "UPDATE conversation_summaries SET parent_conversation_id='c' WHERE conversation_id='a'",
            "UPDATE conversation_summaries SET parent_conversation_id='unknown' WHERE conversation_id='a'",
            "UPDATE conversation_summaries SET conversation_id='../unsafe', parent_conversation_id=NULL WHERE conversation_id='a'",
        ] {
            db.execute_batch(sql).unwrap();
            wb.refresh("Antigravity").unwrap();
            assert!(wb.health().unwrap()[2]["problem"].is_string());
            assert_eq!(page(&wb, "recent", "")["total"], 2);
        }
    }
}
