//! Entries for the work the user can resume. Query by source ID, never by a path or URL supplied by the page.
use super::*;
use std::io::{Read, Seek, SeekFrom};

const MORE: &str = "ClawChat groups";
fn valid_group(id: &str) -> bool {
    id.starts_with("cnv_") && id.len() == 30 && id[4..].bytes().all(|c| c.is_ascii_alphanumeric())
}
pub(super) fn groups_on(db: &Connection) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS (SELECT 1 FROM wb_preferences WHERE id=? AND enabled=1)",
        [MORE],
        |r| r.get(0),
    )?)
}
pub(super) fn toggle_groups(store: &Workbench, allow: bool) -> Result<()> {
    {
        let _lock = store.refresh_locks[source_index("ClawChat")?]
            .lock()
            .map_err(|_| anyhow!("来源正忙"))?;
        let mut db = store.db()?;
        let tx = db.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO wb_preferences VALUES(?,?)",
            params![MORE, allow],
        )?;
        if !allow {
            tx.execute(
                "DELETE FROM items WHERE source='ClawChat' AND id GLOB 'clawgroup:*'",
                [],
            )?;
        }
        tx.commit()?;
    }
    store.refresh("ClawChat")
}
fn memory(cfg: &Config) -> Option<PathBuf> {
    let dir = cfg.group_log.as_ref()?.parent()?.parent()?;
    if dir.file_name()? != "conversations" {
        return None;
    }
    dir.parent()?.canonicalize().ok()
}
pub(super) fn authorized_group(root: &Path, id: &str) -> Option<PathBuf> {
    if !valid_group(id) {
        return None;
    }
    let marker = root.join("groups").join(format!("{id}.md"));
    let dir = root.join("conversations").join(id);
    if !marker.is_file() || marker.canonicalize().ok()? != marker || dir.canonicalize().ok()? != dir
    {
        return None;
    }
    Some(dir)
}
fn group_log(root: &Path, id: &str) -> Option<PathBuf> {
    let dir = authorized_group(root, id)?;
    fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|f| f.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x == "jsonl")
                && p.file_stem().and_then(|n| n.to_str()).is_some_and(|s| {
                    s.len() == 7
                        && chrono::NaiveDate::parse_from_str(&format!("{s}-01"), "%Y-%m-%d").is_ok()
                })
                && p.canonicalize().ok().as_ref() == Some(p)
        })
        .max()
}
pub(super) fn group_paths(cfg: &Config) -> Vec<PathBuf> {
    let Some(root) = memory(cfg) else {
        return vec![];
    };
    let Ok(files) = fs::read_dir(root.join("groups")) else {
        return vec![];
    };
    files
        .flatten()
        .filter_map(|f| group_log(&root, f.path().file_stem()?.to_str()?))
        .filter(|p| {
            p.parent()
                != cfg
                    .group_log
                    .as_deref()
                    .and_then(Path::parent)
                    .and_then(|p| p.canonicalize().ok())
                    .as_deref()
        })
        .collect()
}
fn group_lines(path: &Path) -> Result<Vec<GroupMessage>> {
    let mut out = Vec::new();
    for line in tail(path, 1024 * 1024)?.lines().rev() {
        if let Ok(v) = serde_json::from_str::<GroupMessage>(line)
            && (v.id.starts_with("msg-") || v.id.starts_with("out-"))
            && !v.text.trim().is_empty()
        {
            out.push(v);
            if out.len() == 30 {
                break;
            }
        }
    }
    Ok(out)
}
pub(super) fn extend_groups(cfg: &Config, rows: &mut Vec<Item>) -> Result<()> {
    for path in group_paths(cfg) {
        let Some(g) = path
            .parent()
            .and_then(Path::file_name)
            .and_then(|s| s.to_str())
        else {
            continue;
        };
        let Some(last) = group_lines(&path)?.into_iter().next() else {
            continue;
        };
        let key = format!("clawgroup:{g}");
        let title = last
            .text
            .lines()
            .find(|v| !v.trim().is_empty())
            .unwrap_or("工作群消息")
            .trim()
            .chars()
            .take(90)
            .collect::<String>();
        let updated = chrono::DateTime::parse_from_rfc3339(&last.ts)
            .ok()
            .map(|t| t.timestamp_millis());
        rows.push(Item {
            id: key.clone(),
            work_id: key,
            platform: "ClawChat".into(),
            project: format!("工作群 #{}", &g[g.len() - 6..]),
            title: title.clone(),
            source_title: title,
            updated,
            progress_time: updated,
            progress: Some(format!("{} · 群内最新消息", last.name)),
            owner: Some(last.name),
            category: "review".into(),
            tags: vec!["工作群".into()],
            ..Default::default()
        });
    }
    Ok(())
}

fn tail(path: &Path, limit: u64) -> Result<String> {
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(limit);
    file.seek(SeekFrom::Start(start))?;
    let mut data = Vec::new();
    file.take(limit).read_to_end(&mut data)?;
    Ok(String::from_utf8_lossy(&data).into_owned())
}

fn codex_progress(text: &str) -> Option<String> {
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let m = &v["payload"];
        let kind = m["type"].as_str().unwrap_or_default();
        match kind {
            "turn_aborted" => return Some("本轮已中断".to_owned()),
            "task_started" => return Some("已开始新一轮 · 还没有可读回复".to_owned()),
            "function_call" if m["name"] == "update_plan" => {
                if let Some(plan) = m["arguments"]
                    .as_str()
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
                    && let Some(step) = plan["plan"]
                        .as_array()
                        .and_then(|steps| steps.iter().find(|s| s["status"] == "in_progress"))
                    && let Some(label) = step["step"].as_str()
                {
                    return Some(format!("进行中 · {label}"));
                }
            }
            "task_complete" | "agent_message" | "message" => {
                let body = match kind {
                    "task_complete" => m["last_agent_message"].as_str(),
                    "agent_message" => m["message"].as_str(),
                    _ if m["role"] == "assistant" => m["content"].as_array().and_then(|c| {
                        c.iter()
                            .filter(|part| part["type"] == "output_text")
                            .find_map(|part| part["text"].as_str())
                    }),
                    _ => None,
                };
                if let Some(t) = body.filter(|t| !t.trim().is_empty()) {
                    let tag = if m["phase"] == "commentary" {
                        "最近进展"
                    } else {
                        "最近回复"
                    };
                    return Some(format!(
                        "{tag} · {}",
                        t.trim_start_matches(['#', '*', ' ', '\n'])
                    ));
                }
            }
            _ => {}
        }
    }
    None
}
fn last_answer(text: &str, buddy: bool) -> Option<String> {
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let m = if buddy { &v } else { &v["payload"] };
        if !buddy
            && m["type"] == "task_complete"
            && let Some(s) = m["last_agent_message"].as_str().filter(|s| !s.is_empty())
        {
            return Some(s.to_owned());
        }
        if m["type"] != "message" || m["role"] != "assistant" || m["phase"] == "commentary" {
            continue;
        }
        let Some(parts) = m["content"].as_array() else {
            continue;
        };
        let s = parts
            .iter()
            .filter(|x| x["type"] == "output_text" || x["type"] == "text")
            .filter_map(|x| x["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if !s.trim().is_empty() {
            return Some(s);
        }
    }
    None
}
fn subpath(root: &Path, p: &Path) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let file = p.canonicalize().ok()?;
    (file.starts_with(&root) && file.is_file()).then_some(file)
}
fn session_file(root: &Path, id: &str, buddy: bool) -> Option<PathBuf> {
    if !local_agents::component(id) {
        return None;
    }
    let mut files = vec![];
    for entry in fs::read_dir(root).ok()?.flatten() {
        if !entry.file_type().ok()?.is_dir() {
            continue;
        }
        if buddy {
            if let Some(path) = subpath(root, &entry.path().join(format!("{id}.jsonl"))) {
                files.push((0, false, path))
            }
        } else {
            let dir = entry.path().join(id);
            if !dir.is_dir()
                || !dir
                    .canonicalize()
                    .ok()?
                    .starts_with(root.canonicalize().ok()?)
            {
                continue;
            }
            for p in fs::read_dir(dir).ok()?.flatten() {
                if let Some((v, z)) =
                    crate::providers::dsh::artifact_rank(&p.file_name().to_string_lossy())
                    && let Some(path) = subpath(root, &p.path())
                {
                    files.push((v, z, path))
                }
            }
        }
    }
    files.into_iter().max().map(|(_, _, path)| path)
}
fn answer(cfg: &Config, i: &Item) -> Option<String> {
    if let Some(id) = i.id.strip_prefix("buddy:thread:") {
        let path = session_file(&cfg.buddy_root()?.join("projects"), id, true)?;
        return last_answer(&tail(&path, 4 * 1024 * 1024).ok()?, true);
    }
    if let Some(id) = i.id.strip_prefix("dsh:thread:") {
        let root = cfg.harness_root()?;
        let path = session_file(&root.join("sessions"), id, false)?;
        let parsed = crate::providers::dsh::parser::parse_session_file(&path)?;
        return parsed
            .messages
            .into_iter()
            .rev()
            .find(|m| {
                m.role == crate::models::MessageRole::Assistant
                    && m.tool_name.is_none()
                    && !m.content.trim().is_empty()
            })
            .map(|m| m.content);
    }
    None
}
fn codex_preview(text: &str) -> Option<String> {
    let latest = codex_progress(text);
    let answer = last_answer(text, false);
    let mut lines = Vec::new();
    if let Some(progress) = latest.filter(|s| answer.is_none() || !s.starts_with("最近回复 · "))
    {
        lines.push(progress);
    }
    if let Some(s) = answer {
        lines.push(format!("最近一次可读回复\n\n{s}"))
    }
    (!lines.is_empty()).then(|| lines.join("\n\n"))
}
fn preview(cfg: &Config, i: &Item) -> Result<Value> {
    if let Some(session) = &i.ag {
        return Ok(session.document(i));
    }
    if let Some(id) = i.id.strip_prefix("clawgroup:") {
        let file =
            group_log(&memory(cfg).context("工作群未登记")?, id).context("群记录已移出范围")?;
        return Ok(json!({"kind":"record","records":group_lines(&file)?}));
    }
    if let Some(e) = i
        .entries
        .iter()
        .find(|e| e.kind == "pipeline" && check_available(e))
    {
        return pipeline_section(e, &checked_path(e).context("步骤文件已移动")?);
    }
    let mut blocks = Vec::new();
    if i.id.starts_with("codex:thread:") {
        if let Some(body) = i
            .entries
            .iter()
            .find(|e| e.kind == "source")
            .and_then(checked_path)
            .and_then(|path| tail(&path, 4 * 1024 * 1024).ok())
            .and_then(|text| codex_preview(&text))
        {
            let mut clipped = body.chars().take(40000).collect::<String>();
            if clipped.len() < body.len() {
                clipped.push_str("\n… 请在原应用查看全文");
            }
            blocks.push(clipped);
        }
    } else if let Some(s) = answer(cfg, i).filter(|s| !s.trim().is_empty()) {
        let label = "最近一次可读回复";
        let mut text = s.chars().take(40000).collect::<String>();
        if text.len() < s.len() {
            text.push_str("\n… 请在原应用查看全文")
        }
        blocks.push(format!("{label}\n\n{text}"))
    }
    if let Some(s) = i.progress.as_ref() {
        blocks.push(s.clone())
    }
    if let Some(s) = &i.schedule {
        blocks.push(format!(
            "排期 · {}\n执行结果 · {}\n\n{}",
            s.status,
            s.execution.as_deref().unwrap_or("暂无回执"),
            s.prompt.as_deref().unwrap_or("")
        ));
    }
    for step in &i.steps {
        blocks.push(format!(
            "{} · {}",
            step["status"].as_str().unwrap_or("未标明"),
            step["title"].as_str().unwrap_or("")
        ))
    }
    if blocks.is_empty() {
        blocks.push("本机还没有可读的结果。可以返回原应用查看，或在详情中关联产出文件。".into())
    }
    Ok(json!({"kind":"document","title":i.title,"text":blocks.join("\n\n")}))
}

fn codex_id(i: &Item) -> Option<&str> {
    i.id.strip_prefix("codex:thread:")
        .or_else(|| i.schedule.as_ref()?.target.as_deref())
        .filter(|id| valid_thread_id(id))
}
fn buddy_id(i: &Item) -> Option<&str> {
    i.id.strip_prefix("buddy:thread:")
        .filter(|s| local_agents::component(s))
}
fn action(i: &Item, kind: &str, label: &str) -> Value {
    json!({"id":format!("recent/{kind}/{}",i.id),"kind":"client","available":true,"verified":false,"label":label,"path":null})
}
fn jump(i: &Item) -> Value {
    let label = match i.platform.as_str() {
        "WorkBuddy" if buddy_id(i).is_some() => "回到 WorkBuddy",
        "Codex" if codex_id(i).is_some() => "回到 Codex",
        "ClawChat" if i.id.starts_with("clawchat:") => "回到项目群",
        "Antigravity" if i.ag.is_some() => "回到 Antigravity",
        "Agent API" => return Value::Null,
        other => return action(i, "launch", &format!("打开 {other}")),
    };
    action(i, "launch", label)
}
pub(super) fn links(i: &Item) -> Value {
    let view = if i.id.starts_with("clawchat:") {
        i.entries
            .iter()
            .find(|e| e.kind == "record")
            .map(public_entry)
    } else {
        None
    };
    json!({"jump":jump(i),"preview":view.unwrap_or_else(||action(i,"preview","看结果")),"file":i.entries.iter().find(|e|(e.kind=="artifact" || (i.id.starts_with("codex:workflow:") && e.kind=="source")) && check_available(e)).map(public_entry)})
}

pub(super) fn page(
    db: &Connection,
    groups: &BTreeMap<String, Vec<Item>>,
    query: &str,
    filters: &Filters,
    cursor: usize,
    limit: usize,
) -> Result<Value> {
    let query = query.trim().to_lowercase();
    let mut found = vec![];
    let mut ids = BTreeSet::new();
    let mut owners = BTreeSet::new();
    let mut tags = BTreeSet::new();
    for (branch, items) in groups {
        let Some(first) = items.first() else { continue };
        let edit = work_edit(db, branch, first)?;
        for i in items {
            let workflow = i.id.starts_with("codex:workflow:");
            let chat = i.platform == "ClawChat";
            let tracked = workflow
                || chat
                || i.platform == "Agent API"
                || !i.steps.is_empty()
                || matches!(
                    i.platform.as_str(),
                    "WorkBuddy" | "DeepSeek Harness" | "Antigravity"
                );
            if !ids.insert(&i.id)
                || i.id.starts_with("codex:project:")
                || i.id == "codex:workbench/inventory-source"
            {
                continue;
            }
            let time = [
                i.updated,
                i.progress_time,
                i.delivered,
                i.schedule.as_ref().and_then(|s| s.last),
            ]
            .into_iter()
            .flatten()
            .max();
            if filters.view == "workflows" {
                if !tracked || i.schedule.is_some() {
                    continue;
                }
            } else if workflow
                || (time.is_none() && i.ag.is_none())
                || i.tags.iter().any(|s| s == "已归档")
            {
                continue;
            }
            owners.extend(i.owner.iter().cloned());
            tags.extend(i.tags.iter().cloned());
            let agent_match = i.platform == "Agent API"
                && i.id
                    .split(':')
                    .nth(1)
                    .is_some_and(|id| filters.platforms.iter().any(|s| s == id));
            if !filters.platforms.is_empty()
                && !filters.platforms.contains(&i.platform)
                && !agent_match
            {
                continue;
            }
            if filters
                .category
                .as_deref()
                .is_some_and(|s| !s.is_empty() && s != edit.category)
                || (!filters.owner.is_empty() && Some(&filters.owner) != i.owner.as_ref())
                || (!filters.tag.is_empty() && !i.tags.contains(&filters.tag))
            {
                continue;
            }
            if !query.is_empty()
                && rank_match(&query, &edit, std::slice::from_ref(i)).is_none()
                && ![&i.title, &i.platform, &i.project]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
                && !i.steps.iter().any(|s| {
                    s["title"]
                        .as_str()
                        .is_some_and(|s| s.to_lowercase().contains(&query))
                })
            {
                continue;
            }
            found.push((time, branch, i, edit.clone()));
        }
    }
    found.sort_by_key(|(t, _, i, _)| (std::cmp::Reverse(*t), &i.id));
    let total = found.len();
    let mut rows = vec![];
    for (time, branch, i, mut edit) in found.into_iter().skip(cursor).take(limit.clamp(1, 2000)) {
        if i.work_id != *branch || !is_edited(db, branch)? {
            edit.title.clone_from(&i.title)
        }
        let mut row = summary(&i.id, std::slice::from_ref(i), &edit, false);
        row["updated"] = json!(time);
        if rows.len() < 40
            && i.id.starts_with("codex:thread:")
            && let Some(path) = i
                .entries
                .iter()
                .find(|e| e.kind == "source")
                .and_then(checked_path)
            && let Some(s) = [128 * 1024, 512 * 1024]
                .into_iter()
                .find_map(|n| tail(&path, n).ok().and_then(|t| codex_progress(&t)))
        {
            row["excerpt"] = json!(s.chars().take(180).collect::<String>());
        }
        if i.ag.is_some() {
            row["title"] = json!(i.source_title);
            row["conversationId"] = json!(i.ag.as_ref().map(|c| &c.id));
        }
        activity::annotate(&mut row, i)?;
        row["activity"] = links(i);
        row["branchId"] = json!(branch);
        row["ownerNames"] = json!(i.owner.iter().collect::<Vec<_>>());
        row["activeStep"] = json!(
            i.steps
                .iter()
                .find(|s| s["status"] == "进行中")
                .map(|s| &s["title"])
        );
        row["feedback"] = json!(i.feedback.iter().collect::<Vec<_>>());
        row["activityType"] = json!(if i.schedule.is_some() {
            "定时"
        } else if i.id.starts_with("codex:workflow:") {
            "工作流"
        } else if i.platform == "ClawChat" {
            "工作群"
        } else if i.platform == "Agent API" {
            "上报"
        } else {
            "会话"
        });
        rows.push(row);
    }
    let end = cursor + rows.len();
    Ok(
        json!({"rows":rows,"owners":owners,"tags":tags,"counts":{},"total":total,"next":(end<total).then_some(end)}),
    )
}

pub(super) fn open(store: &Workbench, id: &str) -> Result<Value> {
    let (op, key) = id.split_once('/').context("入口编号无效")?;
    let cfg = store.config()?;
    let i = visible_groups(&*store.db()?)?
        .into_values()
        .flatten()
        .find(|i| i.id == key)
        .context("这条记录已不在可见范围")?;
    if op == "thumbnail" {
        return activity::thumbnail(&i);
    }
    if op == "preview" {
        return preview(&cfg, &i);
    }
    anyhow::ensure!(op == "launch", "入口无效");
    if i.platform == "Antigravity" {
        return antigravity::open(&cfg, &i);
    }
    let mut note = format!(
        "已请求打开 {}，请按标题查找「{}」",
        i.platform,
        i.title.chars().take(36).collect::<String>()
    );
    if i.platform == "Codex" {
        let dest = codex_id(&i).map_or_else(
            || "codex://".to_owned(),
            |tid| format!("codex://threads/{tid}"),
        );
        let shell =
            PathBuf::from(std::env::var_os("WINDIR").context("需要 Windows")?).join("explorer.exe");
        std::process::Command::new(shell)
            .arg(dest)
            .spawn()
            .context("未能打开 Codex")?;
        note = if codex_id(&i).is_some() {
            "已请求 Codex 打开原会话".into()
        } else {
            "已请求打开 Codex。此工作流未绑定会话。".into()
        };
    } else if i.platform == "ClawChat" && i.id.starts_with("clawchat:") {
        note = store.open_project_chat("group")?;
    } else {
        let exe = client_program(&client_entry(&i.id, &i.platform, ""))
            .context("没有找到已安装的应用")?;
        let mut cmd = std::process::Command::new(exe);
        if i.platform == "WorkBuddy"
            && let Some(tid) = buddy_id(&i)
        {
            cmd.arg(format!("workbuddy://chat/{tid}"));
            note = "已请求 WorkBuddy 打开原会话".into();
        } else if i.platform == "DeepSeek Harness" {
            cmd.arg("dsh://open");
        }
        cmd.spawn().context("应用未能启动")?;
    }
    Ok(json!({"kind":"navigation","message":note}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_visible_assistant_text() {
        let s = r#"{"payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"visible"}]}}
{"payload":{"type":"message","role":"assistant","phase":"commentary","content":[{"type":"output_text","text":"interim"}]}}
{"payload":{"type":"reasoning","text":"skip"}}"#;
        assert_eq!(codex_progress(s).as_deref(), Some("最近进展 · interim"));
        assert_eq!(
            codex_progress(&format!(
                "{s}\n{}",
                r#"{"payload":{"type":"turn_aborted"}}"#
            ))
            .as_deref(),
            Some("本轮已中断")
        );
        assert_eq!(last_answer(s, false).as_deref(), Some("visible"));
        let body = codex_preview(s).unwrap();
        assert!(
            body.starts_with("最近进展 · interim")
                && body.ends_with("visible")
                && !body.contains("skip")
        );
        assert_eq!(
            codex_preview(r#"{"payload":{"type":"task_started"}}"#).as_deref(),
            Some("已开始新一轮 · 还没有可读回复")
        );
        assert_eq!(last_answer(r#"{"type":"message","role":"assistant","content":[{"type":"output_text","text":"done"}]}"#,true).as_deref(),Some("done"));
    }
    #[test]
    fn no_free_form_links() {
        let mut i = Item {
            id: "buddy:thread:abc?x=1".into(),
            ..Default::default()
        };
        assert!(buddy_id(&i).is_none());
        i.id = "codex:thread:../".into();
        assert!(codex_id(&i).is_none());
        assert!(!valid_group("cnv_../"));
    }
}
