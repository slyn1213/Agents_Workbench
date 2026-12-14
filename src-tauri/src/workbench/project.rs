//! Native project view and review decisions. Source IDs and branch edits stay intact.
use super::*;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

const ID: &str = "workbench";
const RECORD_BEGIN: &str = "<!-- workbench:auto:begin -->";
const RECORD_END: &str = "<!-- workbench:auto:end -->";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: &'static str,
    title: &'static str,
    action: &'static str,
    platform: &'static str,
    version: String,
    path: Option<String>,
    modified: Option<i64>,
    rejected: Option<String>,
    owner: String,
    result: String,
    available: bool,
    opened: bool,
    digest: Option<String>,
}

fn asset(db: &Connection, cfg: &Config, id: &str) -> Option<PathBuf> {
    if let Ok(file) = db.query_row("SELECT path FROM review_locations WHERE id=?", [id], |r| {
        r.get::<_, String>(0)
    }) {
        let path = PathBuf::from(file);
        return checked_path(&path_entry(
            id,
            "",
            "source",
            path.clone(),
            path.parent()?.to_owned(),
        ));
    }
    let intake = cfg.intake.as_ref()?;
    if id == "inventory" {
        return checked_path(&path_entry(
            "inventory",
            "",
            "source",
            intake.clone(),
            intake.parent()?.to_owned(),
        ));
    }
    let root = project_root(cfg)?;
    checked_path(&path_entry(
        "home",
        "",
        "design",
        root.join("Agents_Workbench-dashboard-v0.6-apple.html"),
        root,
    ))
}

/// Changes to review files invalidate open cards even if a source database
/// did not change, or a file moved out and back between two source scans.
pub(super) fn review_stamp(db: &Connection, cfg: &Config, platform: &str) -> Option<(u64, u64)> {
    let id = match platform {
        "ClawChat" => "home",
        "Codex" => "inventory",
        _ => return None,
    };
    let metadata = fs::metadata(asset(db, cfg, id)?).ok()?;
    let time = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some((metadata.len(), u64::try_from(time.as_millis()).ok()?))
}

pub(super) fn project_root(cfg: &Config) -> Option<PathBuf> {
    let design = cfg.design.as_ref()?.parent()?;
    let intake = cfg.intake.as_ref()?.parent()?.parent()?;
    let root = design.canonicalize().ok()?;
    (root == intake.canonicalize().ok()?).then_some(root)
}

pub(super) fn hash(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 8192];
    loop {
        let len = file.read(&mut buffer)?;
        if len == 0 {
            break;
        }
        digest.update(&buffer[..len]);
    }
    Ok(base16ct::lower::encode_string(digest.finalize().as_slice()))
}

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS review_locations(id TEXT PRIMARY KEY,path TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS review_history(id TEXT PRIMARY KEY, previous TEXT, fingerprint TEXT, previous_at INTEGER, rejected TEXT, prior_rejected TEXT, token TEXT);
        CREATE TABLE IF NOT EXISTS review_items (
            id TEXT PRIMARY KEY, owner TEXT NOT NULL, result TEXT NOT NULL DEFAULT 'pending',
            opened_digest TEXT, decided_digest TEXT, decided_at INTEGER
        );
        INSERT OR IGNORE INTO review_items(id, owner) VALUES ('home', '我'), ('inventory', '我');",
    )?;
    Ok(())
}

pub(super) fn load_feedback(db: &Connection, item: &mut Item) -> Result<()> {
    let Some(v) = item.feedback.as_mut() else {
        return Ok(());
    };
    let (state, seen, decided): (String, Option<String>, Option<String>) = db
        .query_row(
            "SELECT result,opened_digest,decided_digest FROM review_items WHERE id=?",
            [&item.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .unwrap_or_default();
    let digest = v["digest"].as_str().context("上报指纹缺失")?.to_owned();
    let done = decided.as_ref() == Some(&digest);
    v["result"] = if done { json!(state) } else { json!("pending") };
    v["opened"] = json!(seen.as_ref() == Some(&digest));
    v["rejected"] = json!(
        db.query_row(
            "SELECT rejected FROM review_history WHERE id=?",
            [&item.id],
            |row| row.get::<_, Option<String>>(0)
        )
        .optional()?
        .flatten()
    );
    if done {
        item.action = None;
    }
    Ok(())
}

fn save_decision(
    tx: &Connection,
    id: &str,
    operation: &str,
    current: &str,
) -> Result<Option<String>> {
    if operation == "undo" {
        let count=tx.execute("UPDATE review_items SET (result,decided_digest,decided_at)=(SELECT previous,fingerprint,previous_at FROM review_history WHERE id=?1) WHERE id=?1 AND decided_digest=?2 AND owner='我' AND EXISTS(SELECT 1 FROM review_history WHERE id=?1 AND token IS NOT NULL)",params![id,current])?;
        anyhow::ensure!(count == 1, "已不可撤销，请重新核对");
        tx.execute(
            "UPDATE review_history SET rejected=prior_rejected,token=NULL WHERE id=?",
            [id],
        )?;
        return Ok(None);
    }
    let result = if operation == "approve" {
        "approved"
    } else {
        "returned"
    };
    let now = chrono::Utc::now().timestamp_millis();
    let token: String = tx.query_row("SELECT hex(randomblob(16))", [], |r| r.get(0))?;
    tx.execute("INSERT INTO review_history(id,previous,fingerprint,previous_at,rejected,prior_rejected,token)
       SELECT i.id,i.result,i.decided_digest,i.decided_at,CASE WHEN ?2='returned' THEN ?3 ELSE h.rejected END,h.rejected,?4 FROM review_items i LEFT JOIN review_history h ON h.id=i.id WHERE i.id=?1
       ON CONFLICT(id) DO UPDATE SET previous=excluded.previous,fingerprint=excluded.fingerprint,previous_at=excluded.previous_at,rejected=excluded.rejected,prior_rejected=excluded.prior_rejected,token=excluded.token",params![id,result,current,token])?;
    let changes=tx.execute("UPDATE review_items SET result=?1,decided_digest=?2,decided_at=?3 WHERE id=?4 AND owner='我' AND opened_digest=?2 AND decided_digest IS NOT ?2",params![result,current,now,id])?;
    anyhow::ensure!(changes == 1, "请先查看当前版本，已处理的版本不能重复处理");
    Ok(Some(token))
}
fn reviews(db: &Connection, cfg: &Config, items: &[Item]) -> Result<Vec<Review>> {
    let mut result = Vec::new();
    for (id, branch, title, action, platform, version) in [
        (
            "home",
            HOME_DESIGN,
            "首页稿",
            "看首页设计稿",
            "ClawChat",
            "v0.6",
        ),
        (
            "inventory",
            INTAKE,
            "来源清单",
            "验收盘点成果",
            "Codex",
            "v0.1",
        ),
    ] {
        if !items
            .iter()
            .any(|item| item.work_id == branch && item.project_key.as_deref() == Some(ID))
            || (id == "inventory" && !enabled(db, "Codex")?)
        {
            continue;
        }
        let (owner, mut state, opened, decided): (String, String, Option<String>, Option<String>) =
            db.query_row(
                "SELECT owner,result,opened_digest,decided_digest FROM review_items WHERE id=?",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )?;
        let file = asset(db, cfg, id);
        let path = file.as_deref().map(plain_path);
        let modified = file.as_ref().and_then(|p| {
            p.metadata()
                .ok()?
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|v| v.as_millis() as i64)
        });
        let digest = file.as_ref().and_then(|p| hash(p).ok());
        let rejected: Option<String> = db
            .query_row(
                "SELECT rejected FROM review_history WHERE id=?",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .flatten()
            .or_else(|| {
                if state == "returned" {
                    decided.clone()
                } else {
                    None
                }
            });
        let version = if id == "inventory" {
            file.as_ref()
                .and_then(|p| p.file_stem()?.to_str()?.strip_prefix("codex-inventory-"))
                .filter(|s| {
                    s.starts_with('v')
                        && s.len() < 18
                        && s[1..].bytes().all(|b| b.is_ascii_digit() || b == b'.')
                })
                .unwrap_or(version)
        } else {
            version
        };
        if matches!(state.as_str(), "approved" | "returned")
            && digest.is_some()
            && digest != decided
        {
            state = "changed".into();
        }
        result.push(Review {
            id,
            title,
            action,
            platform,
            version: version.to_owned(),
            path,
            modified,
            rejected,
            owner,
            result: state,
            available: digest.is_some(),
            opened: digest.is_some() && digest == opened,
            digest,
        });
    }
    Ok(result)
}

fn project_groups(groups: &BTreeMap<String, Vec<Item>>) -> BTreeMap<String, Vec<String>> {
    let mut projects: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (branch, members) in groups {
        let anchor = members
            .iter()
            .find(|item| item.work_id == *branch)
            .unwrap_or(&members[0]);
        let key = anchor
            .project_key
            .clone()
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| branch.clone());
        projects.entry(key).or_default().push(branch.clone());
    }
    projects
}

fn row(
    db: &Connection,
    cfg: &Config,
    key: &str,
    branches: &[String],
    groups: &BTreeMap<String, Vec<Item>>,
) -> Result<(Edit, Vec<Item>, Vec<Review>, Value)> {
    let mut members = Vec::new();
    let mut branch_rows = Vec::new();
    let mut labels = Vec::new();
    for id in branches {
        let items = &groups[id];
        let anchor = items
            .iter()
            .find(|item| item.work_id == *id)
            .unwrap_or(&items[0]);
        let edit = work_edit(db, id, anchor)?;
        let edited = is_edited(db, id)?;
        let mut branch = summary(id, items, &edit, edited);
        branch["sources"] = json!(items.iter().map(|i| json!({"id":i.id,"platform":i.platform,"title":i.source_title,"owner":i.owner,"updated":i.updated})).collect::<Vec<_>>());
        branch_rows.push(branch);
        labels.push((edited, id.as_str() == HOME_DESIGN, edit));
        members.extend(items.iter().cloned());
    }
    let mut edit = labels
        .iter()
        .max_by_key(|(edited, home, _)| (*edited, *home))
        .context("找不到项目支线")?
        .2
        .clone();
    if !labels.iter().any(|(edited, _, _)| *edited)
        && let Some(project) = members
            .iter()
            .find(|item| item.id.starts_with("codex:project:"))
    {
        edit.project.clone_from(&project.project);
    }
    if branches.len() == 1
        && members.iter().all(|item| item.project_key.is_none())
        && edit.project == "Codex 会话"
    {
        edit.project.clone_from(&edit.title);
    }
    if branches.len() == 1
        && !labels.iter().any(|(changed, _, _)| *changed)
        && members
            .iter()
            .all(|i| i.schedule.is_some() || i.id.starts_with("codex:workflow:"))
    {
        edit.project.clone_from(&edit.title);
    }
    edit.title.clone_from(&edit.project);
    let items = if key == ID {
        reviews(db, cfg, &members)?
    } else {
        Vec::new()
    };
    let mut result = summary(
        key,
        &members,
        &edit,
        labels.iter().any(|(edited, _, _)| *edited),
    );
    let activity = members.iter().max_by_key(|item| item.updated);
    result["activity"] = json!(activity.map(recent::links));
    result["recent"] = json!(
        activity
            .filter(|i| i.source_title != edit.project)
            .map(|item| format!("最近记录 · {}", item.source_title))
    );
    result["ownerNames"] = json!(
        members
            .iter()
            .filter_map(|i| i.owner.as_ref())
            .collect::<BTreeSet<_>>()
    );
    result["reviewItems"] = json!(items);
    result["branches"] = json!(branch_rows);
    result["feedback"] = json!(
        members
            .iter()
            .filter_map(|i| i.feedback.as_ref())
            .collect::<Vec<_>>()
    );
    if key == ID && enabled(db, "ClawChat")? {
        result["handoffs"] = json!([]);
    }
    Ok((edit, members, items, result))
}

impl Workbench {
    /// Only loose, currently visible threads may be filed. Never overwrite a
    /// single-thread decision or partially apply a stale selection.
    pub fn file_threads(&self, ids: &[String], target: &str, undo: bool) -> Result<()> {
        let unique: BTreeSet<_> = ids.iter().collect();
        if ids.is_empty() || ids.len() > 2000 || unique.len() != ids.len() {
            bail!("请重新勾选要整理的会话");
        }
        let mut db = self.db()?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let groups = visible_groups(&tx)?;
        let branch = groups.get(target).context("目标项目已不可见，请重新选择")?;
        let valid_target = target.starts_with("manual/")
            || branch.iter().any(|i| {
                i.work_id == target && i.project_key.as_ref().is_some_and(|s| !s.is_empty())
            });
        if !valid_target {
            bail!("请选一个已登记的项目");
        }
        for id in ids {
            let current = if undo {
                Some(branch)
            } else {
                groups.get(id).filter(|g| g.len() == 1)
            };
            let valid = current.is_some_and(|items| {
                items.iter().any(|i| {
                    i.id == *id
                        && i.work_id == *id
                        && i.project_key.is_none()
                        && local_agents::loose_thread(i)
                })
            });
            if !valid {
                bail!("有会话已移动或不可见，这批没有改动。请刷新后重新选择");
            }
            let changed = if undo {
                tx.execute(
                    "DELETE FROM bindings WHERE id=? AND work_id=?",
                    params![id, target],
                )?
            } else {
                tx.execute(
                    "INSERT OR IGNORE INTO bindings(id,work_id) VALUES(?,?)",
                    params![id, target],
                )?
            };
            if changed != 1 {
                bail!("归属已变化，这批没有改动。请刷新后重新选择");
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn projects(&self, query: &str, filters: &Filters, cursor: usize) -> Result<Value> {
        self.project_page(query, filters, cursor, 100)
    }

    pub fn project_page(
        &self,
        query: &str,
        filters: &Filters,
        cursor: usize,
        limit: usize,
    ) -> Result<Value> {
        let db = self.db()?;
        let cfg = self.config()?;
        let groups = visible_groups(&db)?;
        if matches!(filters.view.as_str(), "recent" | "workflows") {
            return recent::page(&db, &groups, query, filters, cursor, limit);
        }
        let projects = project_groups(&groups);
        let query = query.trim().to_lowercase();
        let mut counts = BTreeMap::<String, usize>::new();
        let mut owners = BTreeSet::new();
        let mut tags = BTreeSet::new();
        let mut ranked = Vec::new();
        for (key, branches) in projects {
            if key.starts_with("clawgroup:") {
                continue;
            }
            let (edit, items, reviews, result) = row(&db, &cfg, &key, &branches, &groups)?;
            let pending = has_action(&items)
                || reviews.iter().any(|r| {
                    r.owner == OWNER && !matches!(r.result.as_str(), "approved" | "returned")
                });
            let has_schedule = items.iter().any(|item| item.schedule.is_some());
            let identified = key.starts_with("manual/")
                || items.iter().any(|i| {
                    i.project_key
                        .as_deref()
                        .is_some_and(|id| !id.trim().is_empty())
                });
            let view = if identified {
                "all"
            } else if has_schedule {
                "schedule"
            } else if items.iter().all(|i| i.id.starts_with("codex:workflow:")) {
                "workflows"
            } else {
                "unsorted"
            };
            owners.extend(items.iter().filter_map(|i| i.owner.clone()));
            owners.extend(reviews.iter().map(|r| r.owner.clone()));
            tags.extend(items.iter().flat_map(|item| item.tags.iter().cloned()));
            let category = &edit.category;
            let category_filter = filters
                .category
                .as_deref()
                .filter(|value| !value.is_empty());
            if category_filter.is_some_and(|value| value != category)
                || (!filters.platforms.is_empty()
                    && !items.iter().any(|i| {
                        filters.platforms.contains(&i.platform)
                            || (i.platform == "Agent API"
                                && i.id
                                    .split(':')
                                    .nth(1)
                                    .is_some_and(|id| filters.platforms.iter().any(|v| v == id)))
                    }))
                || (!filters.owner.is_empty()
                    && !reviews.iter().any(|r| r.owner == filters.owner)
                    && !items
                        .iter()
                        .any(|i| i.owner.as_deref() == Some(&filters.owner)))
                || (!filters.tag.is_empty()
                    && !items.iter().any(|item| item.tags.contains(&filters.tag)))
            {
                continue;
            }
            let contains = |value: &str| value.to_lowercase().contains(&query);
            let rank = rank_match(&query, &edit, &items)
                .map(|(rank, _)| rank)
                .or_else(|| {
                    (contains(&key)
                        || reviews
                            .iter()
                            .any(|r| contains(&r.version) || contains(r.platform))
                        || items.iter().any(|i| {
                            contains(&i.platform)
                                || i.owner.as_deref().is_some_and(contains)
                                || i.tags.iter().any(|t| contains(t))
                        })
                        || result["branches"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|b| b["title"].as_str().is_some_and(contains))
                        || items.iter().any(|i| {
                            contains(&i.title)
                                || i.steps
                                    .iter()
                                    .any(|s| s["title"].as_str().is_some_and(contains))
                                || i.entries.iter().any(|e| {
                                    contains(&e.label)
                                        || e.path
                                            .as_ref()
                                            .and_then(|p| p.file_name())
                                            .is_some_and(|name| contains(&name.to_string_lossy()))
                                })
                        })
                        || reviews.iter().any(|r| {
                            contains(r.title) || contains(r.action) || contains(&r.version)
                        }))
                    .then_some(8)
                });
            let Some(rank) = rank else {
                continue;
            };
            let tracked = items.iter().any(|i| {
                !i.steps.is_empty()
                    || i.platform == "Agent API"
                    || (matches!(
                        i.platform.as_str(),
                        "DeepSeek Harness" | "WorkBuddy" | "Antigravity"
                    ) && i.schedule.is_none())
            });
            let indexed = (tracked && filters.view == "workflows")
                || (has_schedule && filters.view == "schedule");
            if has_schedule
                && items
                    .iter()
                    .any(|i| i.schedule.as_ref().is_some_and(|s| s.execution.is_none()))
            {
                *counts.entry("unknown".into()).or_default() += 1;
            }
            if tracked && view != "workflows" {
                *counts.entry("workflows".into()).or_default() += 1;
            }
            *counts.entry(view.into()).or_default() += 1;
            if indexed || view == filters.view || (filters.view == "action" && pending) {
                *counts.entry(format!("category:{category}")).or_default() += 1;
            }
            if pending {
                *counts.entry("action".into()).or_default() += 1;
            }
            if !indexed && filters.view != view && !(filters.view == "action" && pending) {
                continue;
            }
            ranked.push((rank, !pending, result["updated"].as_i64(), key, result));
        }
        ranked.sort_by(|a, b| {
            (a.0, a.1, std::cmp::Reverse(a.2), &a.3).cmp(&(b.0, b.1, std::cmp::Reverse(b.2), &b.3))
        });
        let total = ranked.len();
        let rows: Vec<_> = ranked
            .into_iter()
            .skip(cursor)
            .take(limit.clamp(1, 2000))
            .map(|(_, _, _, _, row)| row)
            .collect();
        let end = cursor.saturating_add(rows.len());
        Ok(
            json!({"rows":rows,"total":total,"next":(end<total).then_some(end),
            "owners":owners,"tags":tags,"counts":counts}),
        )
    }

    pub fn relocate_review(&self, id: &str, path: PathBuf) -> Result<()> {
        let db = self.db()?;
        let cfg = self.config()?;
        let p = path.canonicalize()?;
        let ext = if id == "home" { "html" } else { "json" };
        anyhow::ensure!(
            matches!(id, "home" | "inventory")
                && p.is_file()
                && p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)),
            "文件格式与原件不一致"
        );
        let groups = visible_groups(&db)?;
        let members: Vec<_> = groups.into_values().flatten().collect();
        anyhow::ensure!(
            reviews(&db, &cfg, &members)?.iter().any(|r| r.id == id),
            "来源已移除"
        );
        db.execute(
            "INSERT OR REPLACE INTO review_locations VALUES(?,?)",
            params![id, plain_path(&p)],
        )?;
        Ok(())
    }

    pub fn review_item(&self, id: &str, operation: &str, digest: Option<&str>) -> Result<Value> {
        self.review_action(id, operation, digest, None)
    }
    pub fn review_action(
        &self,
        id: &str,
        operation: &str,
        digest: Option<&str>,
        undo: Option<&str>,
    ) -> Result<Value> {
        let mut db = self.db()?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let cfg = self.config()?;
        let groups = visible_groups(&tx)?;
        let projects = project_groups(&groups);
        let mut token = None;
        if operation == "undo" {
            let valid: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM review_history WHERE id=? AND token=?)",
                params![id, undo],
                |r| r.get(0),
            )?;
            anyhow::ensure!(valid, "这次决定已经变化");
        }
        if id.starts_with("api:") {
            let original = groups
                .values()
                .flatten()
                .find(|i| i.id == id)
                .and_then(|i| i.feedback.as_ref())
                .context("反馈已失效")?;
            let current = original["digest"].as_str().context("缺少反馈版本")?;
            anyhow::ensure!(Some(current) == digest, "反馈已变化，请重新核对");
            match operation {
                "open" => {
                    tx.execute("INSERT INTO review_items(id,owner,opened_digest) VALUES(?,'我',?) ON CONFLICT(id) DO UPDATE SET opened_digest=excluded.opened_digest",params![id,current])?;
                }
                "return" | "approve" | "undo" => {
                    token = save_decision(&tx, id, operation, current)?;
                }
                _ => bail!("无效操作"),
            }
            tx.commit()?;
            return Ok(json!({"token":token,"warning":null}));
        }
        let branches = projects.get(ID).context("项目当前不可见")?;
        let (_, items, reviews, _) = row(&tx, &cfg, ID, branches, &groups)?;
        let review = reviews
            .iter()
            .find(|r| r.id == id)
            .context("这件事当前不可见")?;
        match operation {
            "folder" => {
                let file = asset(&tx, &cfg, id).context("原件丢失")?;
                launch(file.parent().context("目录不存在")?, "folder")?;
                return Ok(json!({"warning":null}));
            }
            "undo" => {
                let current = review.digest.as_deref().context("原件丢失")?;
                anyhow::ensure!(digest == Some(current), "原件已更新");
                save_decision(&tx, id, "undo", current)?;
            }
            "open" => {
                let path = asset(&tx, &cfg, id).context("原件打不开，请检查文件是否移动")?;
                let current = review.digest.as_deref().context("无法读取原件")?;
                if digest.is_some() && digest != Some(current) {
                    bail!("原件已更新，请关闭后重新查看");
                }
                if id == "home" {
                    // The local approved HTML is opened in the system browser.
                    launch(&path, "html")?;
                } else {
                    let data: Value = serde_json::from_reader(File::open(&path)?)
                        .context("盘点文件格式不完整")?;
                    if data["access"] != "local_only"
                        || !data["threads"].is_array()
                        || !data["workflows"].is_array()
                        || !data["automations"].is_array()
                    {
                        bail!("这份文件缺少完整盘点内容");
                    }
                    launch(&path, "source")?;
                }
                tx.execute(
                    "UPDATE review_items SET opened_digest=? WHERE id=?",
                    params![current, id],
                )?;
            }
            "approve" | "return" => {
                if review.owner != OWNER {
                    bail!("这件事需由 {} 处理", review.owner);
                }
                let current = review.digest.as_deref().context("请先打开完整原件")?;
                if review.result == "returned" || review.result == "approved" {
                    bail!("这版已处理，请等文件更新后再审");
                }
                if !review.opened || digest != Some(current) {
                    bail!("文件已变化，请重新打开原件");
                }
                token = save_decision(&tx, id, operation, current)?;
            }
            "assign-agent" | "assign-self" if id == "inventory" => {
                if review.result == "approved" {
                    bail!("盘点已经验收");
                }
                let owner = if operation == "assign-agent" {
                    "Agent"
                } else {
                    OWNER
                };
                tx.execute(
                    "UPDATE review_items SET owner=? WHERE id=?",
                    params![owner, id],
                )?;
            }
            _ => bail!("未登记的操作"),
        }
        tx.commit()?;
        let warning = if operation == "open" {
            None
        } else {
            sync_record(&db, &cfg, &items)
                .err()
                .map(|error| error.to_string())
        };
        Ok(json!({"warning":warning,"token":token}))
    }

    pub fn project_record(&self) -> Result<Value> {
        let db = self.db()?;
        let cfg = self.config()?;
        let groups = visible_groups(&db)?;
        let projects = project_groups(&groups);
        let branches = projects.get(ID).context("项目当前不可见")?;
        let members: Vec<_> = branches
            .iter()
            .flat_map(|id| groups[id].iter().cloned())
            .collect();
        let record = record_text(&db, &cfg, &members)?;
        match sync_record(&db, &cfg, &members) {
            Ok(text) => Ok(json!({"text":text,"warning":null})),
            Err(error) => Ok(json!({"text":record,"warning":error.to_string()})),
        }
    }
}

fn record_text(db: &Connection, cfg: &Config, items: &[Item]) -> Result<String> {
    let mut lines = vec!["## 当前进展".to_owned()];
    for review in reviews(db, cfg, items)? {
        let status = match review.result.as_str() {
            "approved" if review.id == "home" => format!("已采用 {}", review.version),
            "approved" => format!("{} 已验收", review.version),
            "returned" => format!("{} 已退回修改", review.version),
            "changed" => format!(
                "{} 的文件已更新，等 {} 重新核对",
                review.version, review.owner
            ),
            _ if !review.available => format!("原件暂时打不开，负责人是 {}", review.owner),
            _ => format!(
                "等 {} {}",
                review.owner,
                if review.id == "home" {
                    "看稿"
                } else {
                    "验收"
                }
            ),
        };
        lines.push(format!("- {} · {}", review.title, status));
    }
    Ok(lines.join("\n"))
}

fn merge_record(original: &str, generated: &str) -> Result<String> {
    let block = format!("{RECORD_BEGIN}\n{generated}\n{RECORD_END}");
    match (original.find(RECORD_BEGIN), original.find(RECORD_END)) {
        (None, None) => {
            let gap = if original.is_empty() || original.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            Ok(format!("{original}{gap}{block}\n"))
        }
        (Some(start), Some(end))
            if end >= start + RECORD_BEGIN.len()
                && original.matches(RECORD_BEGIN).count() == 1
                && original.matches(RECORD_END).count() == 1 =>
        {
            Ok(format!(
                "{}{block}{}",
                &original[..start],
                &original[end + RECORD_END.len()..]
            ))
        }
        _ => bail!("项目记录的自动整理段标记不完整，已保留原文件"),
    }
}

fn sync_record(db: &Connection, cfg: &Config, items: &[Item]) -> Result<String> {
    let root = project_root(cfg).context("项目记录目录尚未登记")?;
    let path = root.join("Memory.md");
    let lock_path = root.join(".workbench-memory.lock");
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path)?;
    lock.try_lock().context("项目记录正在更新，请稍后重试")?;
    let mut existing = fs::OpenOptions::new();
    existing.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Allow editors to read, but deny new writers until the replacement.
        existing.share_mode(0x1 | 0x4).custom_flags(0x00200000);
    }
    let mut original = String::new();
    let _held = match existing.open(&path) {
        Ok(mut file) => {
            if fs::symlink_metadata(&path)?.file_type().is_symlink() {
                bail!("项目记录入口已移出登记范围");
            }
            file.read_to_string(&mut original)?;
            Some(file)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => bail!("项目记录正在被编辑或无法打开，已保留原文件"),
    };
    let rendered = merge_record(&original, &record_text(db, cfg, items)?)?;
    if rendered != original {
        let tmp = root.join(format!(".workbench-memory-{}.tmp", std::process::id()));
        let mut draft = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        let saved = (|| -> Result<()> {
            draft.write_all(rendered.as_bytes())?;
            draft.sync_all()?;
            drop(draft);
            if _held.is_none() && path.exists()
                || _held.is_some()
                    && fs::read_to_string(&path).ok().as_deref() != Some(original.as_str())
            {
                bail!("项目记录刚有改动，请重新打开");
            }
            fs::rename(&tmp, &path)?;
            Ok(())
        })();
        if let Err(error) = saved {
            let _ = fs::remove_file(tmp);
            return Err(error).context("项目记录写入失败，已保留上一份");
        }
    }
    Ok(rendered)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_preserves_notes_and_refuses_ambiguous_markers() {
        let text = format!("手写前文\r\n{RECORD_BEGIN}\n旧记录\n{RECORD_END}\r\n手写后文\r\n");
        let expected = text.replace("旧记录", "新记录");
        assert_eq!(merge_record(&text, "新记录").unwrap(), expected);
        assert!(merge_record(RECORD_BEGIN, "新记录").is_err());
    }
}
