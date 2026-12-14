//! Only use source signals to describe execution. Reading a preview is independent.
use super::*;
use base64::Engine;
use sha2::{Digest, Sha256};

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Signals {
    pub unread: Option<bool>,
    pub running: bool,
    turn: Option<String>,
}

// Read only the registered thread IDs. Older installations do not have these tables.
pub(super) fn codex(index: &Connection, runtime: Option<&Connection>, items: &mut [Item]) {
    let mut receipts=index.prepare("SELECT first_unread_turn IS NOT NULL,last_published_turn FROM thread_read_receipts WHERE thread_id=?").ok();
    let mut active = runtime.and_then(|db| {
        db.prepare("SELECT EXISTS(SELECT 1 FROM active_chat_turns WHERE thread_id=?)")
            .ok()
    });
    for item in items {
        let Some(id) = item.id.strip_prefix("codex:thread:") else {
            continue;
        };
        if let Some(stmt) = receipts.as_mut() {
            match stmt
                .query_row([id], |row| {
                    Ok((row.get::<_, bool>(0)?, row.get::<_, Option<String>>(1)?))
                })
                .optional()
            {
                Ok(Some((unread, turn))) => {
                    item.signals.unread = Some(unread);
                    item.signals.turn = turn;
                }
                Ok(None) => {}
                Err(err) => log::warn!("Codex read status unavailable: {err}"),
            }
        }
        if let Some(stmt) = active.as_mut() {
            match stmt.query_row([id], |row| row.get::<_, bool>(0)) {
                Ok(true) => {
                    // Stale active turns can survive an app crash. Require corroborating rollout activity.
                    item.signals.running = item
                        .entries
                        .iter()
                        .find(|e| e.kind == "source")
                        .and_then(checked_path)
                        .and_then(|p| fs::metadata(p).ok()?.modified().ok()?.elapsed().ok())
                        .is_some_and(|age| age.as_secs() < 600);
                }
                Ok(false) => {}
                Err(err) => log::warn!("Codex running status unavailable: {err}"),
            }
        }
    }
}

fn hash(data: &[u8]) -> String {
    base16ct::lower::encode_string(&Sha256::digest(data)[..16])
}

pub(super) fn annotate(row: &mut Value, item: &Item) -> Result<()> {
    let running = item.signals.running
        || item
            .ag
            .as_ref()
            .is_some_and(antigravity::Conversation::running)
        || (item.platform == "Agent API" && item.tags.iter().any(|tag| tag == "进行中"))
        || item
            .schedule
            .as_ref()
            .and_then(|s| s.execution.as_deref())
            .is_some_and(|v| matches!(v, "RUNNING" | "running" | "IN_PROGRESS"));
    let artwork = item
        .entries
        .iter()
        .find(|e| image_type(e).is_some() && check_available(e));
    let attachments = item
        .entries
        .iter()
        .filter(|e| e.kind == "artifact")
        .map(|e| (&e.id, artifact_stamp(e)))
        .collect::<Vec<_>>();
    // Keep local reading decisions stable through a rename, re-filing or a refresh.
    let version = serde_json::to_vec(&(
        item.updated,
        item.progress_time,
        &item.signals.turn,
        &item.progress,
        &item.ag,
        &item.steps,
        item.turns,
        &item.schedule,
        item.delivered,
        &item.evidence,
        attachments,
        running,
    ))?;
    row["reading"] = json!({"key":hash(item.id.as_bytes()),"version":hash(&version),"unread":item.signals.unread,"running":running,
        "artwork":artwork.map(|_|format!("recent/thumbnail/{}",item.id))});
    Ok(())
}
fn image_type(entry: &Entry) -> Option<&'static str> {
    if entry.kind != "artifact" {
        return None;
    }
    match entry
        .path
        .as_deref()?
        .extension()?
        .to_str()?
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => Some("png"),
        "jpeg" | "jpg" => Some("jpeg"),
        "webp" => Some("webp"),
        _ => None,
    }
}
pub(super) fn thumbnail(item: &Item) -> Result<Value> {
    const LIMIT: u64 = 2 * 1024 * 1024;
    let (kind, path) = item
        .entries
        .iter()
        .find_map(|e| Some((image_type(e)?, checked_path(e)?)))
        .context("没有可用的图片预览")?;
    let file = File::open(path)?;
    anyhow::ensure!(file.metadata()?.len() <= LIMIT, "图片较大，请查看原件");
    let mut data = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(file, LIMIT + 1), &mut data)?;
    let valid = match kind {
        "png" => data.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpeg" => data.starts_with(&[0xff, 0xd8, 0xff]),
        "webp" => data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP"),
        _ => false,
    };
    anyhow::ensure!(valid && data.len() as u64 <= LIMIT, "图片无法预览");
    let encoded = base64::engine::general_purpose::STANDARD.encode(data);
    Ok(json!({"kind":"thumbnail","src":format!("data:image/{kind};base64,{encoded}")}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_version_tracks_source_content_not_project_edits() {
        let mut item = Item {
            id: "a".into(),
            title: "private".into(),
            platform: "Agent API".into(),
            ..Default::default()
        };
        let facts = |i: &Item| {
            let mut row = json!({});
            annotate(&mut row, i).unwrap();
            row["reading"].clone()
        };
        let before = facts(&item);
        assert!(!before.to_string().contains("private"));
        item.project = "other".into();
        item.signals.unread = Some(true);
        assert_eq!(before["version"], facts(&item)["version"]);
        item.progress = Some("received".into());
        assert_ne!(before["version"], facts(&item)["version"]);
        item.tags = vec!["进行中".into()];
        assert_eq!(facts(&item)["running"], true);
        item.tags.clear();
        item.progress = Some("正在运行".into());
        assert_eq!(facts(&item)["running"], false);
    }
    #[test]
    fn active_turn_needs_live_source_and_recent_rollout() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("session.jsonl");
        fs::write(&file, "{}").unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE active_chat_turns(thread_id TEXT);
        CREATE TABLE thread_read_receipts(thread_id TEXT,first_unread_turn TEXT,last_published_turn TEXT);
        INSERT INTO active_chat_turns VALUES('first');
        INSERT INTO thread_read_receipts VALUES('first',NULL,'t1'),('second','t2','t2');").unwrap();
        let mut items = ["first", "second"].map(|id| Item {
            id: format!("codex:thread:{id}"),
            entries: vec![path_entry(
                "file",
                "local",
                "source",
                file.clone(),
                dir.path().to_path_buf(),
            )],
            ..Default::default()
        });
        codex(&db, Some(&db), &mut items);
        assert!(items[0].signals.running);
        assert!(!items[1].signals.running);
        assert_eq!(items[0].signals.unread, Some(false));
        assert_eq!(items[1].signals.unread, Some(true));
    }
    #[test]
    fn thumbnail_rejects_outside_and_false_image() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("allowed");
        fs::create_dir(&dir).unwrap();
        for file in [dir.join("example.png"), tmp.path().join("outside.png")] {
            fs::write(&file, b"<html>").unwrap();
            let item = Item {
                entries: vec![path_entry(
                    "image",
                    "artifact",
                    "artifact",
                    file,
                    dir.clone(),
                )],
                ..Default::default()
            };
            assert!(thumbnail(&item).is_err());
        }
    }
}
