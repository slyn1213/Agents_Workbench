//! Local work catalog. The webview supplies IDs and filter text, never launch commands.
mod activity;
mod antigravity;
mod chat_navigation;
pub(crate) mod intake_api;
mod local_agents;
mod project;
mod recent;
mod registration;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, anyhow, bail};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub(crate) const PLATFORMS: [&str; 5] = [
    "Codex",
    "ClawChat",
    "Antigravity",
    "WorkBuddy",
    "DeepSeek Harness",
];
const PROJECT: &str = "本地工作项目";
const HOME_DESIGN: &str = "workbench/home-design";
const INTAKE: &str = "workbench/intake";
const OWNER: &str = "我";
const CATEGORIES: [(&str, &str); 8] = [
    ("operations", "经营分析与周月报"),
    ("planning", "商业策划与经营服务"),
    ("content", "短视频、口播与摄影"),
    ("space", "空间设计与 CAD"),
    ("market", "选址、直播与市场情报"),
    ("web", "网站、看板与软件"),
    ("system", "工作流与工具维护"),
    ("review", "待归类"),
];

#[derive(Clone, Default, Serialize, Deserialize)]
struct Entry {
    id: String,
    label: String,
    kind: String,
    path: Option<PathBuf>,
    root: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    record: Option<String>,
    #[serde(default)]
    verified: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Item {
    id: String,
    work_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ag: Option<antigravity::Conversation>,
    #[serde(default)]
    signals: activity::Signals,
    platform: String,
    project: String,
    #[serde(default)]
    project_key: Option<String>,
    title: String,
    category: String,
    source_title: String,
    updated: Option<i64>,
    #[serde(default)]
    progress: Option<String>,
    #[serde(default)]
    progress_time: Option<i64>,
    evidence: Option<String>,
    owner: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    entries: Vec<Entry>,
    schedule: Option<Schedule>,
    action: Option<Action>,
    #[serde(skip)]
    file_reviews: Vec<Action>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    steps: Vec<Value>,
    #[serde(default)]
    turns: Option<u64>,
    #[serde(default)]
    delivered: Option<i64>,
    #[serde(default)]
    feedback: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    handoff: Option<Value>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Schedule {
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    last: Option<i64>,
    rule: String,
    status: String,
    next: Option<i64>,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    execution: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Action {
    title: String,
    owner: String,
    open: bool,
    evidence: String,
    #[serde(default)]
    waiting: Option<String>,
    #[serde(default, rename = "entryId")]
    entry_id: Option<String>,
    #[serde(default)]
    opened: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Edit {
    project: String,
    title: String,
    category: String,
    aliases: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Config {
    intake: Option<PathBuf>,
    design: Option<PathBuf>,
    group_log: Option<PathBuf>,
    codex_root: Option<PathBuf>,
    antigravity_root: Option<PathBuf>,
    antigravity_folder: Option<PathBuf>,
    buddy_root: Option<PathBuf>,
    harness_root: Option<PathBuf>,
}

pub struct Workbench {
    db: Mutex<Connection>,
    config_path: PathBuf,
    defaults: Config,
    api_address: Mutex<Option<String>>,
    refresh_locks: [Mutex<()>; PLATFORMS.len()],
    refreshing: [AtomicBool; PLATFORMS.len()],
}

#[derive(Deserialize)]
pub struct Filters {
    view: String,
    platforms: Vec<String>,
    owner: String,
    tag: String,
    #[serde(default)]
    category: Option<String>,
}

struct RefreshFlag<'a>(&'a AtomicBool);

impl Drop for RefreshFlag<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

impl Workbench {
    pub fn new(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let db = Connection::open(dir.join("workbench.sqlite"))?;
        db.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA secure_delete=ON;
             CREATE TABLE IF NOT EXISTS sources (
               id TEXT PRIMARY KEY, enabled INTEGER NOT NULL DEFAULT 1,
               last_success INTEGER, problem TEXT, count INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS items (
               id TEXT PRIMARY KEY, source TEXT NOT NULL, data TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS edits (id TEXT PRIMARY KEY, data TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS file_reviews (entry_id TEXT PRIMARY KEY, opened TEXT, approved TEXT);
             CREATE TABLE IF NOT EXISTS work_files (id INTEGER PRIMARY KEY, source_id TEXT NOT NULL, path TEXT NOT NULL, UNIQUE(source_id,path));
             CREATE TABLE IF NOT EXISTS bindings (id TEXT PRIMARY KEY, work_id TEXT NOT NULL);",
        )?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS wb_preferences(id TEXT PRIMARY KEY,enabled INTEGER NOT NULL)")?;
        project::init(&db)?;
        intake_api::init(&db)?;
        for name in PLATFORMS {
            db.execute("INSERT OR IGNORE INTO sources(id) VALUES (?)", [name])?;
        }
        Ok(Self {
            db: Mutex::new(db),
            config_path: dir.join("sources.json"),
            defaults: Config::default(),
            api_address: Mutex::new(None),
            refresh_locks: Default::default(),
            refreshing: Default::default(),
        })
    }

    fn db(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.db.lock().map_err(|_| anyhow!("工作库暂不可用"))
    }

    fn config(&self) -> Result<Config> {
        match fs::read(&self.config_path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(self.defaults.clone()),
            Err(err) => Err(err.into()),
        }
    }

    pub fn refresh(&self, source: &str) -> Result<()> {
        let index = source_index(source)?;
        let _source_lock = self.refresh_locks[index]
            .lock()
            .map_err(|_| anyhow!("来源刷新暂不可用"))?;
        {
            let conn = self.db()?;
            if !enabled(&conn, source)? {
                return Ok(());
            }
        }
        self.refreshing[index].store(true, Ordering::Relaxed);
        let _refresh_flag = RefreshFlag(&self.refreshing[index]);
        let rows = self.config().and_then(|config| match source {
            "Codex" => load_codex(&config),
            "ClawChat" => {
                let mut rows = load_clawchat(&config)?;
                if recent::groups_on(&*self.db()?)? {
                    recent::extend_groups(&config, &mut rows)?;
                }
                Ok(rows)
            }
            "Antigravity" => antigravity::load(&config),
            "WorkBuddy" => local_agents::buddy(&config),
            "DeepSeek Harness" => local_agents::harness(&config),
            _ => unreachable!(),
        });
        // A source may have been revoked while its external database was being read.
        let mut conn = self.db()?;
        if !enabled(&conn, source)? {
            return Ok(());
        }
        match rows {
            Ok(rows) => {
                let transaction = conn.transaction()?;
                transaction.execute("DELETE FROM items WHERE source=?", [source])?;
                for item in &rows {
                    transaction.execute(
                        "INSERT INTO items VALUES (?, ?, ?)",
                        params![item.id, source, serde_json::to_string(item)?],
                    )?;
                }
                transaction.execute(
                    "UPDATE sources SET last_success=?, problem=NULL, count=? WHERE id=?",
                    params![chrono::Utc::now().timestamp_millis(), rows.len(), source],
                )?;
                transaction.commit()?;
            }
            Err(problem) => {
                conn.execute(
                    "UPDATE sources SET problem=? WHERE id=?",
                    params![public_problem(&problem), source],
                )?;
            }
        }
        drop(conn);

        Ok(())
    }

    // Source timestamps include SQLite's WAL. Periodic reconciliation also covers
    // same-size replacements and edits to automation files referenced by the intake.
    fn source_stamp(&self, name: &str) -> Result<Vec<(u64, Option<std::time::SystemTime>)>> {
        let config = self.config()?;
        let mut paths = vec![self.config_path.clone()];
        let (root, database) = match name {
            "Codex" => {
                paths.extend(config.intake);
                if let Some(root) = &config.codex_root {
                    paths.extend([
                        root.join("sqlite/codex.db"),
                        root.join("sqlite/codex.db-wal"),
                    ]);
                }
                (config.codex_root, "state_5.sqlite")
            }
            "Antigravity" => (config.antigravity_root, "conversation_summaries.db"),
            "WorkBuddy" => (config.buddy_root(), "workbuddy.db"),
            "DeepSeek Harness" => {
                if let Some(root) = config.harness_root() {
                    paths.extend([
                        root.join("storages/schedule.json"),
                        root.join("storages/workspace.json"),
                        root.join("storages/session_projcache/sessions"),
                    ]);
                }
                (None, "")
            }
            "ClawChat" => {
                if recent::groups_on(&*self.db()?)? {
                    paths.extend(recent::group_paths(&config));
                }
                if let Some(log) = config.group_log {
                    paths.push(latest_group_log(&log)?);
                    paths.push(log);
                }
                (None, "")
            }
            _ => bail!("未登记的来源"),
        };
        if let Some(root) = root {
            paths.push(root.join(database));
            paths.push(root.join(format!("{database}-wal")));
        }
        Ok(paths
            .iter()
            .map(|path| match fs::metadata(path) {
                Ok(metadata) => (metadata.len(), metadata.modified().ok()),
                Err(_) => (0, None),
            })
            .collect())
    }

    pub fn monitor(&self, name: &str) {
        let mut previous = None;
        let mut last = None;
        loop {
            if self.db().and_then(|db| enabled(&db, name)).unwrap_or(false) {
                let stamp = self.source_stamp(name).ok();
                if previous != stamp
                    || last.is_none_or(|t: std::time::Instant| t.elapsed().as_secs() >= 60)
                {
                    if let Err(error) = self.refresh(name) {
                        log::warn!("Work catalog refresh for {name}: {error}");
                    }
                    previous = stamp;
                    last = Some(std::time::Instant::now());
                }
            } else {
                previous = None;
                last = None;
            }
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
    }

    pub fn health(&self) -> Result<Value> {
        let conn = self.db()?;
        let cfg = self.config().ok();
        let more = recent::groups_on(&conn)?;
        let mut stmt = conn
            .prepare("SELECT id,enabled,last_success,problem,count FROM sources ORDER BY rowid")?;
        let rows = stmt
            .query_map([], |row| {
                let platform: String = row.get(0)?;
                let is_enabled: bool = row.get(1)?;
                let file_stamp = if is_enabled {
                    cfg.as_ref()
                        .and_then(|cfg| project::review_stamp(&conn, cfg, &platform))
                } else {
                    None
                };
                let children=if platform=="Antigravity" && is_enabled {
                    Some(conn.query_row("SELECT COALESCE(SUM(json_array_length(data,'$.ag.children')),0) FROM items WHERE source='Antigravity'",[],|row|row.get::<_,u64>(0))?)
                }else{None};
                Ok(json!({
                    "childCount":children,
                    "groupScope":more && platform=="ClawChat","platform": platform, "enabled": is_enabled, "fileStamp": file_stamp,
                    "lastSuccess": row.get::<_, Option<i64>>(2)?,
                    "problem": row.get::<_, Option<String>>(3)?,
                    "count": row.get::<_, i64>(4)?,
                    "refreshing": source_index(&platform)
                        .is_ok_and(|index| self.refreshing[index].load(Ordering::Relaxed)),
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!(rows))
    }

    pub fn scope(&self, source: &str, allow: bool) -> Result<()> {
        if source == "ClawChat groups" {
            return recent::toggle_groups(self, allow);
        }
        source_index(source)?;
        {
            let mut conn = self.db()?;
            let transaction = conn.transaction()?;
            transaction.execute(
                "UPDATE sources SET enabled=? WHERE id=?",
                params![allow, source],
            )?;
            if !allow {
                transaction.execute("DELETE FROM items WHERE source=?", [source])?;
                transaction.execute(
                    "UPDATE sources SET count=0,last_success=NULL,problem=NULL WHERE id=?",
                    [source],
                )?;
            }
            transaction.commit()?;
            if !allow {
                conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;
            }
        }
        if allow {
            self.refresh(source)?;
        }
        Ok(())
    }

    pub fn list(&self, query: &str, filters: &Filters, cursor: usize) -> Result<Value> {
        let conn = self.db()?;
        let groups = visible_groups(&conn)?;
        let mut ranked = Vec::new();
        let mut owners = BTreeSet::new();
        let mut tags = BTreeSet::new();
        let mut counts = BTreeMap::<String, usize>::new();
        let query = query.trim().to_lowercase();
        for (id, items) in &groups {
            let Some(item) = items.first() else { continue };
            let edit = work_edit(&conn, id, item)?;
            for owner in items.iter().filter_map(|item| item.owner.as_deref()) {
                owners.insert(owner);
            }
            tags.extend(items.iter().flat_map(|item| &item.tags));
            *counts.entry("all".into()).or_default() += 1;
            *counts.entry(edit.category.clone()).or_default() += 1;
            if has_action(items) {
                *counts.entry("action".into()).or_default() += 1;
            }
            if items.iter().any(|item| item.schedule.is_some()) {
                *counts.entry("schedule".into()).or_default() += 1;
            }
            if !matches_filter(items, &edit, filters) {
                continue;
            }
            if let Some((rank, reason)) = rank_match(&query, &edit, items) {
                let mut row = summary(id, items, &edit, is_edited(&conn, id)?);
                row["reason"] = json!(reason);
                ranked.push((rank, progress(items).and_then(|p| p.progress_time), id, row));
            }
        }
        ranked.sort_by_key(|(rank, time, id, _)| (*rank, std::cmp::Reverse(*time), *id));
        let total = ranked.len();
        let rows: Vec<_> = ranked
            .into_iter()
            .skip(cursor)
            .take(100)
            .map(|(_, _, _, row)| row)
            .collect();
        let end = cursor.saturating_add(rows.len());
        let next = (end < total).then_some(end);
        Ok(
            json!({ "rows": rows, "total": total, "next": next, "owners": owners, "tags": tags, "counts": counts }),
        )
    }

    pub fn detail(&self, id: &str) -> Result<Value> {
        let conn = self.db()?;
        let groups = visible_groups(&conn)?;
        let items = groups.get(id).context("当前范围内找不到这条工作")?;
        let anchor = items
            .iter()
            .find(|item| item.work_id == id)
            .unwrap_or(&items[0]);
        let edit = work_edit(&conn, id, anchor)?;
        let mut result = summary(id, items, &edit, is_edited(&conn, id)?);
        let mut siblings = Vec::new();
        for (other_id, others) in &groups {
            if other_id == id {
                continue;
            }
            let other = work_edit(&conn, other_id, &others[0])?;
            let same_project = match (&items[0].project_key, &others[0].project_key) {
                (Some(left), Some(right)) => left == right,
                _ => false,
            };
            if same_project {
                siblings.push(json!({"id": other_id, "title": other.title, "quick": quick_entry(others).map(public_entry)}));
            }
        }
        result["siblings"] = json!(siblings);
        result["aliases"] = json!(edit.aliases);
        result["sources"] =
            json!(items.iter().map(|item| json!({
            "id": item.id, "bound": item.work_id != id, "platform": item.platform,
            "owner":item.owner, "updated":item.updated, "title": item.source_title, "evidence": item.evidence, "tags": item.tags,
            "progress": item.progress, "progressTime": item.progress_time,
            "entries": item.entries.iter().map(public_entry).collect::<Vec<_>>(),
            "steps":item.steps,"turns":item.turns,"delivered":item.delivered,"schedule": item.schedule, "action": item.action.as_ref().filter(|a| a.open),
        })).collect::<Vec<_>>());
        Ok(result)
    }

    pub fn edit(
        &self,
        id: &str,
        project: &str,
        title: &str,
        category: &str,
        aliases: &str,
    ) -> Result<()> {
        if [project, title]
            .iter()
            .any(|text| text.trim().is_empty() || text.chars().count() > 140)
            || aliases.chars().count() > 500
            || !CATEGORIES.iter().any(|(code, _)| *code == category)
        {
            bail!("请核对项目、支线名和分类");
        }
        let conn = self.db()?;
        if !visible_groups(&conn)?.contains_key(id) {
            bail!("当前范围内找不到这条工作");
        }
        write_edit(&conn, id, project, title, category, aliases)
    }

    pub fn bind(&self, source_ref: &str, target: &str) -> Result<()> {
        let conn = self.db()?;
        let groups = visible_groups(&conn)?;
        if groups
            .get(target)
            .is_some_and(|items| items.iter().any(|item| item.id == source_ref))
        {
            return Ok(());
        }
        if !groups.values().flatten().any(|item| item.id == source_ref)
            || !groups.contains_key(target)
        {
            bail!("关联的工作或来源已不可见");
        }
        conn.execute(
            "INSERT INTO bindings VALUES (?,?) ON CONFLICT(id) DO UPDATE SET work_id=excluded.work_id",
            [source_ref, target],
        )?;
        Ok(())
    }

    pub fn new_branch(&self, source_ref: &str, title: &str, category: &str) -> Result<()> {
        if title.trim().is_empty()
            || title.chars().count() > 140
            || !CATEGORIES.iter().any(|(id, _)| *id == category)
        {
            bail!("请核对支线名称和分类");
        }
        let mut conn = self.db()?;
        let groups = visible_groups(&conn)?;
        let item = groups
            .values()
            .flatten()
            .find(|item| item.id == source_ref)
            .context("来源已不可见")?;
        let id = format!("manual/{}", item.id);
        let transaction = conn.transaction()?;
        write_edit(&transaction, &id, title, title, category, "")?;
        transaction.execute(
            "INSERT INTO bindings VALUES (?,?) ON CONFLICT(id) DO UPDATE SET work_id=excluded.work_id",
            [source_ref, id.as_str()],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn unbind(&self, id: &str) -> Result<()> {
        let conn = self.db()?;
        if !visible_groups(&conn)?
            .values()
            .flatten()
            .any(|item| item.id == id)
        {
            bail!("来源已不可见");
        }
        conn.execute("DELETE FROM bindings WHERE id=?", [id])?;
        Ok(())
    }

    pub fn file_review(&self, entry_id: &str, complete: bool) -> Result<()> {
        let conn = self.db()?;
        let (_, entry) = visible_entry(&conn, entry_id)?.context("来源已移出可见范围")?;
        if entry.kind != "artifact" || !entry.id.starts_with("artifact:") {
            bail!("请选择本项目关联的产出文件");
        }
        let stamp = artifact_stamp(&entry).context("待审原件已移动或无法读取")?;
        if complete {
            let updated = conn.execute(
                "UPDATE file_reviews SET approved=? WHERE entry_id=? AND opened=?",
                params![stamp, entry_id, stamp],
            )?;
            if updated == 0 {
                bail!("请先打开当前版本的原件");
            }
        } else {
            conn.execute("INSERT INTO file_reviews(entry_id) VALUES(?) ON CONFLICT(entry_id) DO UPDATE SET approved=NULL,opened=NULL WHERE approved IS NOT NULL",[entry_id])?;
        }
        Ok(())
    }

    pub fn attach_file(&self, source_id: &str, path: &Path) -> Result<()> {
        let conn = self.db()?;
        if !visible_groups(&conn)?
            .values()
            .flatten()
            .any(|i| i.id == source_id)
        {
            bail!("来源已移出可见范围");
        }
        let path = path.canonicalize()?;
        if !path.is_file() || !supported_artifact(&path) {
            bail!("请选择视频、图片、PDF、文本或 Office 文档");
        }
        conn.execute(
            "INSERT OR IGNORE INTO work_files(source_id,path) VALUES(?,?)",
            params![source_id, plain_path(&path)],
        )?;
        Ok(())
    }

    pub fn open(&self, id: &str, copy: bool) -> Result<Value> {
        if !copy && let Some(action) = id.strip_prefix("recent/") {
            return recent::open(self, action);
        }
        let conn = self.db()?;
        let Some((item, entry)) = visible_entry(&conn, id)? else {
            return Ok(json!({"kind":"forbidden","message":"入口已不在当前可见范围"}));
        };
        if entry.kind == "record" && !copy {
            let config = self.config()?;
            let log = config.group_log.as_deref().context("群工作记录未登记")?;
            let path =
                if entry.id.starts_with("wm:group-message:") || entry.id == "wm:group-history" {
                    latest_group_log(log)?
                } else {
                    log.to_owned()
                };
            let references = entry.record.as_deref().context("消息编号缺失")?;
            let records = group_messages(&path, Some(references))?;
            if records.is_empty() {
                return Ok(json!({"kind":"missing","message":"原工作记录已不可读"}));
            }
            return Ok(json!({"kind":"record","records": records}));
        }
        if entry.kind == "client" && !copy {
            if entry.id == "wm:group:client" && item.platform == "ClawChat" {
                drop(conn);
                let message = self.open_project_chat("group")?;
                return Ok(json!({"kind":"navigation", "message":message}));
            }
            if item.platform == "Antigravity" {
                drop(conn);
                return antigravity::open(&self.config()?, &item);
            }
            open_client(&item, &entry, &self.config()?)?;
            return Ok(json!({"kind":"launched","platform":item.platform}));
        }
        let Some(path) = checked_path(&entry) else {
            return Ok(json!({"kind":"missing","message":"目标不存在、已移动或不在登记范围"}));
        };
        if copy {
            return Ok(json!({"kind":"path","path": plain_path(&path)}));
        }
        if entry.kind == "pipeline" {
            return pipeline_section(&entry, &path);
        }
        let opened = (entry.kind == "artifact")
            .then(|| artifact_stamp(&entry))
            .flatten();
        if let Err(error) = launch(&path, &entry.kind) {
            return Ok(json!({"kind":"unavailable","message": error.to_string()}));
        }
        if let Some(stamp) = opened {
            conn.execute(
                "UPDATE file_reviews SET opened=? WHERE entry_id=?",
                params![stamp, id],
            )?;
        }
        Ok(json!({"kind":"launched","platform": item.platform}))
    }

    pub fn relocation_kind(&self, id: &str) -> Result<&'static str> {
        let conn = self.db()?;
        visible_entry(&conn, id)?.context("入口已失效或不在当前范围")?;
        match id {
            "wm:design-file" => Ok("design"),
            "wm:intake-folder" => Ok("folder"),
            _ => bail!("此入口由来源索引维护"),
        }
    }

    pub fn relocate(&self, id: &str, path: PathBuf) -> Result<()> {
        let conn = self.db()?;
        let (item, entry) = visible_entry(&conn, id)?.context("入口已失效或不在当前范围")?;
        let mut config = self.config()?;
        match entry.id.as_str() {
            "wm:design-file" => {
                if !path.is_file()
                    || !path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
                {
                    bail!("请选择可用的 Markdown 设计稿");
                }
                config.design = Some(path.canonicalize()?);
            }
            "wm:intake-folder" => {
                if !path.is_dir() {
                    bail!("请选择可用的本地目录");
                }
                config.antigravity_folder = Some(path.canonicalize()?);
            }
            _ => bail!("此入口由来源索引维护"),
        }
        let next = self.config_path.with_extension("tmp");
        fs::write(&next, serde_json::to_vec_pretty(&config)?)?;
        fs::rename(next, &self.config_path)?;
        drop(conn);
        self.refresh(&item.platform)
    }
}

fn source_index(source: &str) -> Result<usize> {
    PLATFORMS
        .iter()
        .position(|&platform| platform == source)
        .context("未登记的来源")
}

fn public_problem(err: &anyhow::Error) -> String {
    if let Some(rusqlite::Error::SqliteFailure(code, _)) = err.downcast_ref() {
        return match code.code {
            rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked => {
                "来源数据库正在使用，可以稍后刷新"
            }
            _ => "来源数据库无法读取，请核对权限和表结构",
        }
        .into();
    }
    err.chain()
        .next()
        .map_or("来源读取失败".into(), |err| err.to_string())
}

fn enabled(conn: &Connection, source: &str) -> Result<bool> {
    Ok(
        conn.query_row("SELECT enabled FROM sources WHERE id=?", [source], |row| {
            row.get(0)
        })?,
    )
}

fn visible_groups(conn: &Connection) -> Result<BTreeMap<String, Vec<Item>>> {
    let mut stmt = conn.prepare(
        "SELECT i.data, b.work_id FROM items i JOIN sources s ON s.id=i.source
         LEFT JOIN bindings b ON b.id=i.id WHERE s.enabled=1 ORDER BY i.id",
    )?;
    let mut files = BTreeMap::<String, Vec<Entry>>::new();
    let mut attachments = conn.prepare("SELECT f.id,f.source_id,f.path FROM work_files f JOIN items i ON i.id=f.source_id JOIN sources s ON s.id=i.source WHERE s.enabled=1 ORDER BY f.id")?;
    let entries = attachments.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            PathBuf::from(r.get::<_, String>(2)?),
        ))
    })?;
    for entry in entries {
        let (id, source, path) = entry?;
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name())
            && supported_artifact(&path)
        {
            files.entry(source).or_default().push(path_entry(
                format!("artifact:{id}"),
                &format!("打开产出 · {}", name.to_string_lossy()),
                "artifact",
                path.clone(),
                parent.to_owned(),
            ));
        }
    }
    let mut review_query = conn.prepare("SELECT entry_id,opened,approved FROM file_reviews")?;
    let reviews = review_query
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                (
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ),
            ))
        })?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    let mut groups = BTreeMap::<String, Vec<Item>>::new();
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
    })?;
    for row in rows {
        let (data, binding) = row?;
        let mut item: Item = serde_json::from_str(&data)?;
        if item.platform == "Agent API" && item.feedback.is_some() {
            project::load_feedback(conn, &mut item)?;
        }
        if let Some(extra) = files.remove(&item.id) {
            for file in &extra {
                if let Some((opened, approved)) = reviews.get(&file.id) {
                    let stamp = artifact_stamp(file);
                    if stamp.is_none() || &stamp != approved {
                        item.file_reviews.push(Action {
                            title: format!("审核 {}", file.label.trim_start_matches("打开产出 · ")),
                            owner: OWNER.into(),
                            open: true,
                            evidence: item.source_title.clone(),
                            waiting: item.owner.clone(),
                            entry_id: Some(file.id.clone()),
                            opened: stamp.is_some() && &stamp == opened,
                        });
                    }
                }
            }
            item.entries.extend(extra);
        }
        if item.schedule.is_some()
            && binding
                .as_ref()
                .is_some_and(|target| target != &item.work_id)
        {
            groups
                .entry(item.work_id.clone())
                .or_default()
                .push(item.clone());
        }
        groups
            .entry(binding.unwrap_or_else(|| item.work_id.clone()))
            .or_default()
            .push(item);
    }
    Ok(groups)
}

fn visible_entry(conn: &Connection, id: &str) -> Result<Option<(Item, Entry)>> {
    Ok(visible_groups(conn)?
        .into_values()
        .flatten()
        .find_map(|item| {
            let entry = item.entries.iter().find(|entry| entry.id == id)?.clone();
            Some((item, entry))
        }))
}

fn is_edited(conn: &Connection, id: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM edits WHERE id=?)",
        [id],
        |row| row.get(0),
    )?)
}

fn write_edit(
    conn: &Connection,
    id: &str,
    project: &str,
    title: &str,
    category: &str,
    aliases: &str,
) -> Result<()> {
    let value = Edit {
        project: project.trim().into(),
        title: title.trim().into(),
        category: category.into(),
        aliases: aliases.trim().into(),
    };
    conn.execute(
        "INSERT INTO edits VALUES (?,?) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
        params![id, serde_json::to_string(&value)?],
    )?;
    Ok(())
}

fn work_edit(conn: &Connection, id: &str, original: &Item) -> Result<Edit> {
    let value: Option<String> = conn
        .query_row("SELECT data FROM edits WHERE id=?", [id], |r| r.get(0))
        .optional()?;
    Ok(match value {
        Some(value) => serde_json::from_str(&value)?,
        None => Edit {
            project: original.project.clone(),
            title: original.title.clone(),
            category: original.category.clone(),
            aliases: String::new(),
        },
    })
}

fn progress(items: &[Item]) -> Option<&Item> {
    items
        .iter()
        .filter(|item| item.progress.is_some())
        .max_by_key(|item| item.progress_time)
}

fn has_action(items: &[Item]) -> bool {
    actions(items).next().is_some()
}

fn actions(items: &[Item]) -> impl Iterator<Item = &Action> {
    items
        .iter()
        .flat_map(|item| item.action.iter().chain(item.file_reviews.iter()))
        .filter(|action| action.open && action.owner == OWNER && !action.evidence.is_empty())
}

fn matches_filter(items: &[Item], edit: &Edit, filters: &Filters) -> bool {
    let view_matches = match filters.view.as_str() {
        "all" => true,
        "action" => has_action(items),
        "schedule" => items.iter().any(|item| item.schedule.is_some()),
        category => category == edit.category,
    };
    view_matches
        && (filters.platforms.is_empty()
            || items
                .iter()
                .any(|item| filters.platforms.contains(&item.platform)))
        && (filters.owner.is_empty()
            || items
                .iter()
                .any(|item| item.owner.as_deref() == Some(&filters.owner)))
        && (filters.tag.is_empty() || items.iter().any(|item| item.tags.contains(&filters.tag)))
}

fn rank_match(query: &str, edit: &Edit, items: &[Item]) -> Option<(u8, &'static str)> {
    if query.is_empty() {
        return Some((0, ""));
    }
    if edit.title.to_lowercase() == query {
        return Some((0, "工作名完全匹配"));
    }
    // Use SessionView's literal substring matcher, including two-character Chinese queries.
    let contains = |text: &str| text.to_lowercase().contains(query);
    let label = CATEGORIES
        .iter()
        .find(|(id, _)| *id == edit.category)
        .map_or("", |(_, label)| label);
    [
        (contains(&edit.title), "工作名包含"),
        (contains(&edit.aliases), "别名包含"),
        (
            items.iter().any(|i| {
                i.schedule
                    .as_ref()
                    .and_then(|s| s.prompt.as_deref())
                    .is_some_and(contains)
            }),
            "任务说明包含",
        ),
        (contains(&edit.project), "项目名包含"),
        (contains(label), "分类包含"),
        (
            items
                .iter()
                .any(|i| i.progress.as_deref().is_some_and(contains)),
            "进展包含",
        ),
        (
            items.iter().any(|i| {
                contains(&i.source_title) || i.ag.as_ref().is_some_and(|c| c.matches(query))
            }),
            "来源标题包含",
        ),
    ]
    .into_iter()
    .enumerate()
    .find(|(_, (hit, _))| *hit)
    .map(|(idx, (_, why))| ((idx + 1) as u8, why))
}

fn quick_entry(items: &[Item]) -> Option<&Entry> {
    let available = || {
        items.iter().flat_map(|item| &item.entries).filter(|entry| {
            entry.verified && !entry.id.starts_with("ag:child:") && check_available(entry)
        })
    };
    available()
        .find(|entry| entry.kind == "design")
        .or_else(|| available().next())
}

fn summary(id: &str, items: &[Item], edit: &Edit, edited: bool) -> Value {
    let latest = progress(items);
    let step_source = items
        .iter()
        .filter(|i| !i.steps.is_empty())
        .max_by_key(|i| i.updated);
    let turns = items
        .iter()
        .filter(|i| i.turns.is_some())
        .max_by_key(|i| i.updated)
        .and_then(|i| i.turns);
    let steps = step_source.map(|i| i.steps.len());
    let done = step_source.map(|i| i.steps.iter().filter(|s| s["status"] == "已完成").count());
    let schedules = items
        .iter()
        .filter_map(|i| {
            let mut s = json!(i.schedule.as_ref()?);
            s["delivered"] = json!(i.delivered);
            Some(s)
        })
        .collect::<Vec<_>>();
    let platforms: BTreeSet<_> = items.iter().map(|item| &item.platform).collect();
    json!({
        "id": id, "project": edit.project, "title": edit.title, "category": edit.category,
        "updated": items.iter().filter_map(|item| item.updated).max(), "platforms": platforms,
        "progress": latest.and_then(|item| item.progress.as_deref()),
        "progressTime": latest.and_then(|item| item.progress_time),
        "evidence": latest.and_then(|item| item.evidence.as_deref()),
        "directory":items.iter().flat_map(|i|&i.entries).find(|e|e.kind=="folder" && !e.id.starts_with("ag:child:") && check_available(e)).map(public_entry),
        "handoffs":items.iter().filter(|i|i.platform=="ClawChat").filter_map(|i|i.handoff.as_ref()).filter(|h|h["messageId"].as_str().is_some_and(|id|!id.is_empty()) && (h["state"]=="posted_in_group" || (h["state"]=="accepted" && h["acceptanceId"].as_str().is_some_and(|id|!id.is_empty())))).collect::<Vec<_>>(),
        "quick": quick_entry(items).map(public_entry), "edited": edited,
        "actions": actions(items).collect::<Vec<_>>(),
        "schedules":schedules, "turnCount":turns,"stepDone":done,"stepTotal":steps,
        "stepAgent":step_source.map(|i|&i.platform),"stepActive":step_source.is_some_and(|i|i.steps.iter().any(|s|s["status"]=="进行中")),
        "agentIds":items.iter().filter(|i|i.platform=="Agent API").filter_map(|i|i.id.split(':').nth(1)).collect::<BTreeSet<_>>(),
    })
}

fn public_entry(entry: &Entry) -> Value {
    let label = if entry.id == "wm:group:client" {
        "去 ClawChat 项目群"
    } else {
        &entry.label
    };
    json!({"id": entry.id, "label": label, "kind": entry.kind,
        "available": check_available(entry), "path": entry.path.as_deref().map(plain_path),
        "verified": entry.verified})
}

fn check_available(entry: &Entry) -> bool {
    if entry.kind == "client" {
        return client_program(entry).is_some();
    }
    entry.kind == "record" || checked_path(entry).is_some()
}

fn checked_path(entry: &Entry) -> Option<PathBuf> {
    let configured = entry.path.as_ref()?;
    let root = entry.root.as_ref()?.canonicalize().ok()?;
    let target = configured.canonicalize().ok()?;
    let correct_kind = if entry.kind == "folder" {
        target.is_dir()
    } else {
        target.is_file()
    };
    (correct_kind && target.starts_with(root)).then_some(target)
}

fn plain_path(path: &Path) -> String {
    let value = path.to_string_lossy();
    if let Some(unc) = value.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{unc}");
    }
    value.strip_prefix(r"\\?\").unwrap_or(&value).into()
}

fn artifact_stamp(entry: &Entry) -> Option<String> {
    let path = checked_path(entry)?;
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(format!("{}:{}", metadata.len(), modified.as_nanos()))
}

fn supported_artifact(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "pdf"
                | "txt"
                | "md"
                | "csv"
                | "docx"
                | "pptx"
                | "xlsx"
                | "mp4"
                | "mov"
                | "png"
                | "jpg"
                | "jpeg"
                | "webp"
        )
    })
}

fn client_program(entry: &Entry) -> Option<PathBuf> {
    let (base, relative) = match entry.record.as_deref()? {
        "WorkBuddy" => (
            PathBuf::from(std::env::var_os("ProgramFiles")?),
            "WorkBuddy/WorkBuddy.exe",
        ),
        "DeepSeek Harness" => (
            dirs::data_local_dir()?,
            "Programs/DeepSeek Harness/DeepSeek Harness.exe",
        ),
        "ClawChat" => (dirs::data_local_dir()?, "Programs/ClawChat/ClawChat.exe"),
        "Antigravity" => (
            dirs::data_local_dir()?,
            "Programs/antigravity/Antigravity.exe",
        ),
        "Codex" => (
            dirs::home_dir()?,
            ".codex/plugins/.plugin-appserver/codex.exe",
        ),
        _ => return None,
    };
    let exe = base.join(relative);
    exe.is_file().then_some(exe)
}

fn client_entry(id: &str, platform: &str, label: &str) -> Entry {
    Entry {
        id: format!("{id}:client"),
        label: label.into(),
        kind: "client".into(),
        record: Some(platform.into()),
        ..Entry::default()
    }
}

fn open_client(item: &Item, entry: &Entry, config: &Config) -> Result<()> {
    let program = client_program(entry).context("客户端未安装在登记位置")?;
    let mut command = std::process::Command::new(program);
    if entry.record.as_deref() == Some("Codex") {
        let id = item
            .id
            .strip_prefix("codex:thread:")
            .context("缺少来源会话")?;
        if !valid_thread_id(id)
            || !item
                .entries
                .iter()
                .any(|e| e.kind == "source" && checked_path(e).is_some())
        {
            bail!("原会话文件不可用");
        }
        command
            .env(
                "CODEX_HOME",
                config.codex_root.as_ref().context("Codex 来源未登记")?,
            )
            .arg("resume")
            .arg(id);
        if let Some(path) = item
            .entries
            .iter()
            .find(|e| e.kind == "folder")
            .and_then(checked_path)
        {
            command.current_dir(path);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x00000010); // CREATE_NEW_CONSOLE
        }
    }
    command.spawn().context("Windows 未能启动客户端")?;
    Ok(())
}

fn valid_thread_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

fn launch(path: &Path, kind: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var_os("WINDIR").context("Windows 系统目录不可用")?;
        let path = plain_path(path);
        let app = match kind {
            "artifact"
                if Path::new(&path).extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("txt") || ext.eq_ignore_ascii_case("md")
                }) =>
            {
                PathBuf::from(&windir).join("System32/notepad.exe")
            }
            "artifact" if supported_artifact(Path::new(&path)) => {
                PathBuf::from(&windir).join("explorer.exe")
            }
            "folder" | "html" => PathBuf::from(&windir).join("explorer.exe"),
            "design" | "source" => PathBuf::from(&windir).join("System32/notepad.exe"),
            _ => bail!("入口类型不可用"),
        };
        std::process::Command::new(app)
            .arg(path)
            .spawn()
            .context("Windows 未能启动目标应用")?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (path, kind);
        bail!("此入口仅在 Windows 上可用")
    }
}

fn source_db(path: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .context("来源数据库路径不可用")?;
    db.busy_timeout(std::time::Duration::from_millis(400))?;
    Ok(db)
}

fn path_entry(
    id: impl Into<String>,
    label: &str,
    kind: &str,
    path: PathBuf,
    root: PathBuf,
) -> Entry {
    Entry {
        id: id.into(),
        label: label.into(),
        kind: kind.into(),
        path: Some(path),
        root: Some(root),
        record: None,
        verified: matches!(kind, "folder" | "design"),
    }
}

fn load_codex(config: &Config) -> Result<Vec<Item>> {
    let root = config.codex_root.as_deref().context("Codex 根目录未登记")?;
    let snapshot = config.intake.as_deref().context("Codex 快照未登记")?;
    let snapshot: Value = serde_json::from_slice(&fs::read(snapshot).context("Codex 快照不可读")?)?;
    if snapshot["access"] != "local_only" {
        bail!("Codex 快照缺少本地范围声明");
    }
    let db = source_db(&root.join("state_5.sqlite"))?;
    let read = db.unchecked_transaction()?;
    let has_cwd: bool = read.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('threads') WHERE name='cwd')",
        [],
        |r| r.get(0),
    )?;
    let cwd_column = if has_cwd { "t.cwd" } else { "NULL" };
    let lookup_sql = format!(
        "SELECT t.id, COALESCE(NULLIF(t.name,''), NULLIF(t.title,''), t.id),
             t.rollout_path, COALESCE(t.updated_at_ms, 1000 * t.updated_at), t.project_id,
             p.name, NULLIF(t.agent_nickname,''), t.thread_source, t.archived, {cwd_column}
         FROM threads t LEFT JOIN projects p ON p.id=t.project_id"
    );
    let mut lookup = read.prepare(&format!("{lookup_sql} WHERE t.id=?"))?;
    let mut items = Vec::new();
    let mut seen = BTreeSet::new();
    for row in array(&snapshot, "threads")? {
        let id = required(row, "id")?;
        if !seen.insert(id) {
            continue;
        }
        let key = format!("codex:thread:{id}");
        let category = category(row);
        let live = lookup.query_row([id], read_thread).optional()?;
        items.push(live.map_or_else(
            || Item {
                id: key.clone(),
                work_id: key,
                platform: "Codex".into(),
                project: "Codex 会话".into(),
                source_title: id.into(),
                title: format!("Codex 会话 {id}"),
                category: category.clone(),
                updated: row["last_updated_ms"].as_i64(),
                tags: vec!["会话".into()],
                ..Item::default()
            },
            |thread| codex_thread(root, thread, &category),
        ));
    }
    let since = chrono::DateTime::parse_from_rfc3339(required(&snapshot, "generated_at")?)?
        .timestamp_millis();
    let mut latest = read.prepare(&format!(
        "{lookup_sql} WHERE t.thread_source IN ('user','chatgpt_handoff','agent_created_thread')
         AND COALESCE(t.created_at_ms,1000*t.created_at)>?",
    ))?;
    if snapshot_path_is_project_inventory(config) {
        let registered = config.intake.as_ref().context("Codex 快照未登记")?;
        let directory = registered.parent().context("盘点目录未登记")?;
        items.push(Item {
            id: "codex:workbench/inventory-source".into(),
            work_id: "workbench/inventory-source".into(),
            platform: "Codex".into(),
            project: PROJECT.into(),
            project_key: Some("workbench".into()),
            title: "Codex 资料来源".into(),
            category: "web".into(),
            source_title: "Codex 本机资料盘点".into(),
            updated: Some(since),
            entries: vec![path_entry(
                "wm:codex-inventory",
                "打开 Codex 盘点文件",
                "source",
                registered.clone(),
                directory.to_owned(),
            )],
            ..Item::default()
        });
    }
    let approved_projects = array(&snapshot, "native_project_ids")?;
    for thread in latest.query_map([since], read_thread)? {
        let thread = thread?;
        if !seen.contains(thread.id.as_str())
            && ((thread.project_key.is_none()
                && !thread.archived
                && matches!(thread.source.as_deref(), Some("user" | "chatgpt_handoff")))
                || thread.project_key.as_deref().is_some_and(|project| {
                    approved_projects
                        .iter()
                        .any(|entry| entry.as_str() == Some(project))
                }))
        {
            items.push(codex_thread(root, thread, "review"));
        }
    }
    let has_roots: bool = read.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='project_roots')",
        [],
        |r| r.get(0),
    )?;
    let mut projects = read.prepare("SELECT name, updated_at_ms FROM projects WHERE id=?")?;
    for project in approved_projects {
        let id = project.as_str().context("项目缺少标识")?;
        let project = projects
            .query_row([id], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)))
            .optional()?;
        if let Some((title, updated)) = project {
            let key = format!("codex:project:{id}");
            let mut entries = Vec::new();
            if has_roots {
                let mut statement = read.prepare(
                    "SELECT path FROM project_roots WHERE project_id=? ORDER BY position,path",
                )?;
                for path in statement.query_map([id], |r| r.get::<_, String>(0))? {
                    let path = PathBuf::from(path?);
                    if path.is_absolute()
                        && let Some(name) = path.file_name()
                    {
                        entries.push(path_entry(
                            format!("{key}:root:{}", plain_path(&path)),
                            &format!("打开项目目录 · {}", name.to_string_lossy()),
                            "folder",
                            path.clone(),
                            path,
                        ));
                    }
                }
            }
            items.push(Item {
                id: key.clone(),
                work_id: key,
                platform: "Codex".into(),
                project: title.clone(),
                project_key: Some(id.into()),
                title: "项目索引".into(),
                source_title: title,
                category: "review".into(),
                tags: vec!["原生项目".into()],
                entries,
                updated,
                ..Item::default()
            });
        }
    }
    for row in array(&snapshot, "workflows")? {
        let id = required(row, "id")?;
        let title = required(row, "label")?;
        let key = format!("codex:workflow:{id}");
        items.push(Item {
            id: key.clone(),
            work_id: key.clone(),
            platform: "Codex".into(),
            project: "工作流".into(),
            title: title.into(),
            source_title: title.into(),
            category: category(row),
            tags: vec!["工作流".into()],
            entries: workflow_entries(&key, row, &snapshot, config),
            ..Item::default()
        });
    }
    let timing_path = root.join("sqlite/codex.db");
    let timing = timing_path
        .is_file()
        .then(|| source_db(&timing_path))
        .transpose()?;
    activity::codex(&read, timing.as_ref(), &mut items);
    for row in array(&snapshot, "automations")? {
        let id = required(row, "id")?;
        let key = format!("codex:schedule:{id}");
        let live = automation_fields(root, id)?;
        let title = live
            .get("name")
            .cloned()
            .unwrap_or_else(|| format!("定时 · {id}"));
        let (next, last) = if let Some(db) = &timing {
            db.query_row(
                "SELECT next_run_at,last_run_at FROM automations WHERE id=?",
                [id],
                |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?)),
            )
            .optional()?
            .unwrap_or_default()
        } else {
            (None, None)
        };
        let execution = if let Some(db) = &timing {
            db.query_row("SELECT status FROM automation_runs WHERE automation_id=? ORDER BY updated_at DESC, created_at DESC LIMIT 1", [id], |r| r.get::<_,Option<String>>(0)).optional()?.flatten()
        } else {
            None
        };
        let folder = root.join("automations").join(id);
        let mut entries = vec![path_entry(
            format!("{key}:config"),
            "打开原配置",
            "source",
            folder.join("automation.toml"),
            root.join("automations"),
        )];
        if let Some(target) = live.get("target_thread_id")
            && let Some(thread) = lookup.query_row([target], read_thread).optional()?
        {
            let thread_item = codex_thread(root, thread, "review");
            for mut entry in thread_item
                .entries
                .into_iter()
                .filter(|e| e.kind != "client")
            {
                entry.id = format!("{key}:target:{}", entry.id);
                entries.push(entry);
            }
        }
        let state = match live.get("status").map(String::as_str) {
            Some("PAUSED") => "已暂停",
            Some("ACTIVE") => "排期已启用",
            _ => "状态待核",
        };
        items.push(Item {
            id: key.clone(),
            work_id: key,
            platform: "Codex".into(),
            project: title.clone(),
            entries,
            title: title.clone(),
            source_title: title,
            category: category(row),
            tags: vec!["定时".into()],
            schedule: Some(Schedule {
                rule: live
                    .get("rrule")
                    .cloned()
                    .or_else(|| row["rrule"].as_str().map(str::to_owned))
                    .unwrap_or_default(),
                status: state.into(),
                prompt: live.get("prompt").cloned(),
                target: live.get("target_thread_id").cloned(),
                last,
                next,
                timezone: None,
                execution,
            }),
            ..Item::default()
        });
    }
    Ok(items)
}

fn workflow_entries(key: &str, row: &Value, snapshot: &Value, config: &Config) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    for field in ["entrypoints", "locations"] {
        for value in row[field].as_array().into_iter().flatten() {
            let Some(path) = value["path"]
                .as_str()
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
            else {
                continue;
            };
            let Some(name) = path.file_name() else {
                continue;
            };
            if !seen.insert(path.clone()) {
                continue;
            }
            let kind = if path.is_dir() { "folder" } else { "source" };
            let label = if kind == "folder" {
                "打开工作目录"
            } else {
                "打开工作流原件"
            };
            if let Some(parent) = path.parent() {
                entries.push(path_entry(
                    format!("{key}:{field}:{}", plain_path(&path)),
                    &format!("{label} · {}", name.to_string_lossy()),
                    kind,
                    path.clone(),
                    parent.to_owned(),
                ));
            }
        }
    }
    for id in row["pipeline_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let Some(reference) = snapshot["pipelines"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == id)
            .and_then(|p| p["entrypoint"].as_str())
        else {
            continue;
        };
        let Some((file, _anchor)) = reference.rsplit_once('#') else {
            continue;
        };
        let path = PathBuf::from(file);
        if path.is_absolute()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            && let Some(parent) = path.parent()
        {
            let mut entry = path_entry(
                format!("{key}:pipeline:{id}"),
                &format!("查看 {id} 制作步骤"),
                "pipeline",
                path.clone(),
                parent.to_owned(),
            );
            entry.record = Some(id.to_owned());
            entries.push(entry);
        }
    }
    if entries.is_empty()
        && let Some(path) = config.intake.as_ref()
        && let Some(parent) = path.parent()
    {
        entries.push(path_entry(
            format!("{key}:index"),
            "打开工作流索引原件",
            "source",
            path.clone(),
            parent.to_owned(),
        ));
    }
    entries
}

fn pipeline_section(entry: &Entry, path: &Path) -> Result<Value> {
    let id = entry.record.as_deref().context("缺少管线编号")?;
    let text = fs::read_to_string(path)?;
    let mut lines = text.lines().skip_while(|line| {
        line.strip_prefix("## ")
            .and_then(|s| s.split_whitespace().next())
            != Some(id)
    });
    let title = lines
        .next()
        .context("原件中未找到这条管线")?
        .trim_start_matches("## ");
    let section = lines
        .take_while(|line| !line.starts_with("## ") && !line.starts_with("# "))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(json!({"kind":"document","title":title,"text":section.trim()}))
}

fn snapshot_path_is_project_inventory(config: &Config) -> bool {
    project::project_root(config).is_some()
        && config
            .intake
            .as_ref()
            .and_then(|path| path.file_name())
            .is_some_and(|name| name == "codex-inventory-v0.1.json")
}

struct Thread {
    id: String,
    title: String,
    file: PathBuf,
    updated: Option<i64>,
    project_key: Option<String>,
    project: Option<String>,
    owner: Option<String>,
    source: Option<String>,
    archived: bool,
    cwd: Option<PathBuf>,
}

fn read_thread(row: &rusqlite::Row<'_>) -> rusqlite::Result<Thread> {
    Ok(Thread {
        id: row.get(0)?,
        title: row.get(1)?,
        file: PathBuf::from(row.get::<_, String>(2)?),
        updated: row.get(3)?,
        project_key: row
            .get::<_, Option<String>>(4)?
            .filter(|key| !key.trim().is_empty()),
        project: row.get(5)?,
        owner: row.get(6)?,
        source: row.get(7)?,
        archived: row.get(8)?,
        cwd: row.get::<_, Option<String>>(9)?.map(PathBuf::from),
    })
}

fn codex_thread(root: &Path, thread: Thread, category: &str) -> Item {
    let key = format!("codex:thread:{}", thread.id);
    let mut entries = Vec::new();
    // Windows may store a verbatim path for a rollout even if the selected root
    // is a normal drive path. Compare in one form, then check canonical containment on use.
    let root = PathBuf::from(plain_path(root));
    let path = if thread.file.is_absolute() {
        PathBuf::from(plain_path(&thread.file))
    } else {
        root.join(thread.file)
    };
    if let Some(log_root) = ["sessions", "archived_sessions"]
        .iter()
        .map(|name| root.join(name))
        .find(|log_root| path.starts_with(log_root))
    {
        entries.push(path_entry(
            format!("{key}:file"),
            "打开 Codex 会话文件",
            "source",
            path,
            log_root,
        ));
    }
    if let Some(cwd) = thread.cwd.filter(|p| p.is_absolute() && p.is_dir()) {
        entries.push(path_entry(
            format!("{key}:cwd"),
            "打开工作目录",
            "folder",
            cwd.clone(),
            cwd,
        ));
    }
    if valid_thread_id(&thread.id)
        && entries
            .iter()
            .any(|e| e.kind == "source" && checked_path(e).is_some())
    {
        entries.push(client_entry(&key, "Codex", "在 Codex 终端继续此会话"));
    }
    let mut tags = vec![
        match thread.source.as_deref() {
            Some("chatgpt_handoff") => "ChatGPT 交接",
            Some("agent_created_thread") => "Agent 会话",
            _ => "会话",
        }
        .into(),
    ];
    if thread.archived {
        tags.push("已归档".into());
    }
    Item {
        id: key.clone(),
        work_id: key,
        platform: "Codex".into(),
        project: thread.project.unwrap_or_else(|| "Codex 会话".into()),
        project_key: thread.project_key,
        source_title: thread.title.clone(),
        title: thread.title,
        category: category.into(),
        owner: thread.owner,
        updated: thread.updated,
        tags,
        entries,
        ..Item::default()
    }
}

fn automation_fields(root: &Path, id: &str) -> Result<BTreeMap<String, String>> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        bail!("定时标识格式异常");
    }
    let path = root.join("automations").join(id).join("automation.toml");
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error).context("无法读取 Codex 定时配置"),
    };
    let config: toml::Table = toml::from_str(&text).context("无法解析 Codex 定时配置")?;
    Ok(["name", "status", "rrule", "prompt", "target_thread_id"]
        .into_iter()
        .filter_map(|key| Some((key.to_owned(), config.get(key)?.as_str()?.to_owned())))
        .collect())
}

fn category(value: &Value) -> String {
    value["category_id"]
        .as_str()
        .filter(|value| CATEGORIES.iter().any(|(code, _)| code == value))
        .unwrap_or("review")
        .into()
}

fn array<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>> {
    value[key].as_array().context("快照缺少索引字段")
}

fn required<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key].as_str().context("索引条目缺少标识")
}

#[derive(Serialize, Deserialize)]
struct GroupMessage {
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    agent_stage: Option<&'static str>,
    #[serde(default, rename = "from")]
    sender_id: String,
    id: String,
    ts: String,
    name: String,
    text: String,
    #[serde(default, skip_serializing)]
    files: Vec<GroupFile>,
}

#[derive(Deserialize)]
struct GroupFile {
    // Evicted attachments can retain just a name and byte count.
    // Never reconstruct a local path from a display name.
    path: Option<PathBuf>,
    #[serde(default)]
    evicted: bool,
}

fn is_registered_group_dir(dir: &Path) -> bool {
    let Some(root) = dir
        .parent()
        .and_then(Path::parent)
        .and_then(|p| p.canonicalize().ok())
    else {
        return false;
    };
    let Some(id) = dir.file_name().and_then(|p| p.to_str()) else {
        return false;
    };
    recent::authorized_group(&root, id).is_some_and(|path| dir.canonicalize().ok() == Some(path))
}
fn latest_group_log(configured: &Path) -> Result<PathBuf> {
    let parent = configured.parent().context("项目群记录目录未登记")?;
    if !is_registered_group_dir(parent) {
        bail!("项目群记录目录超出登记范围");
    }
    let mut latest = configured.to_owned();
    for entry in fs::read_dir(parent)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "jsonl")
            && path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| {
                s.len() == 7
                    && chrono::NaiveDate::parse_from_str(&format!("{s}-01"), "%Y-%m-%d").is_ok()
            })
            && path > latest
        {
            latest = path;
        }
    }
    Ok(latest)
}

fn group_messages(path: &Path, references: Option<&str>) -> Result<Vec<GroupMessage>> {
    if !path.parent().is_some_and(is_registered_group_dir) {
        bail!("ClawChat 只允许读取已登记项目群");
    }
    let parent = path.parent().context("未登记群目录")?.canonicalize()?;
    let path = path.canonicalize().context("ClawChat 工作记录无法打开")?;
    if path.parent() != Some(parent.as_path()) {
        bail!("记录文件已移出登记群目录");
    }
    if !path.parent().is_some_and(is_registered_group_dir) {
        bail!("ClawChat 记录路径已改到登记范围外");
    }
    let mut messages = Vec::new();
    let mut newest_time = None;
    for line in BufReader::new(File::open(path).context("ClawChat 工作记录不可读")?).lines()
    {
        let line = line.context("ClawChat 工作记录读取失败")?;
        let value: Value = serde_json::from_str(&line).context("ClawChat 工作记录格式未识别")?;
        if let Some(id) = value["id"].as_str()
            && (id.starts_with("msg-")
                || (references.is_some() && id.starts_with("out-") && value["role"] == "self"))
            && references.is_none_or(|ids| ids.split(',').any(|reference| id == reference))
            && value["text"].is_string()
            && value["name"].is_string()
            && value["ts"].is_string()
        {
            let message: GroupMessage =
                serde_json::from_value(value).context("ClawChat 工作记录字段不完整")?;
            if references.is_none() {
                let Ok(time) = chrono::DateTime::parse_from_rfc3339(&message.ts) else {
                    continue;
                };
                if newest_time.is_some_and(|last| time < last) {
                    continue;
                }
                newest_time = Some(time);
                if messages.len() == 30 {
                    messages.remove(0);
                }
            }
            messages.push(message);
        }
    }
    Ok(messages)
}

fn load_clawchat(config: &Config) -> Result<Vec<Item>> {
    let group_log = config
        .group_log
        .as_deref()
        .context("ClawChat 项目群未登记")?;
    let latest_log = latest_group_log(group_log)?;
    let history = group_messages(&latest_log, None)?;
    let recent_ids = history
        .iter()
        .map(|msg| msg.id.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let mut group_entries = vec![client_entry("wm:group", "ClawChat", "去 ClawChat 项目群")];
    if !recent_ids.is_empty() {
        group_entries.push(Entry {
            id: "wm:group-history".into(),
            label: "查看项目群近期记录".into(),
            kind: "record".into(),
            record: Some(recent_ids),
            verified: false,
            ..Entry::default()
        });
    }
    if let Some(dir) = latest_log.parent() {
        for msg in &history {
            for (index, file) in msg.files.iter().enumerate() {
                if !file.evicted
                    && let Some(path) = file.path.as_deref()
                    && path.starts_with("files")
                    && supported_artifact(path)
                    && let Some(name) = path.file_name()
                {
                    group_entries.push(path_entry(
                        format!("wm:group-file:{}:{index}", msg.id),
                        &format!("打开群附件 · {}", name.to_string_lossy()),
                        "artifact",
                        dir.join(path),
                        dir.join("files"),
                    ));
                }
            }
        }
    }
    let activity = history
        .into_iter()
        .filter_map(|msg| {
            let time = chrono::DateTime::parse_from_rfc3339(&msg.ts)
                .ok()?
                .timestamp_millis();
            Some((time, msg))
        })
        .max_by_key(|(time, _)| *time);
    let mut rows = Vec::new();
    if let Some((time, message)) = activity {
        group_entries.push(Entry {
            id: format!("wm:group-message:{}", message.id),
            label: "查看群消息".into(),
            kind: "record".into(),
            record: Some(message.id.clone()),
            verified: true,
            ..Entry::default()
        });
        rows.push(Item {
            id: format!(
                "clawchat:{}/activity",
                latest_log
                    .parent()
                    .and_then(Path::file_name)
                    .and_then(|p| p.to_str())
                    .context("未登记群目录")?
            ),
            work_id: "workbench/group-activity".into(),
            project_key: Some("workbench".into()),
            platform: "ClawChat".into(),
            project: PROJECT.into(),
            category: "web".into(),
            title: "已登记的 ClawChat 项目群".into(),
            source_title: "本项目的 ClawChat 群".into(),
            updated: Some(time),
            evidence: Some(message.id.clone()),
            progress: Some(format!(
                "{} · {}",
                message.name,
                message.text.trim().chars().take(125).collect::<String>()
            )),
            progress_time: Some(time),
            entries: group_entries,
            ..Item::default()
        });
    }
    if rows.is_empty() {
        bail!("项目群还没有可读取的消息")
    }
    Ok(rows)
}
