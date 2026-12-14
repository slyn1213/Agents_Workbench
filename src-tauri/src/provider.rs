use crate::models::{Message, SessionMeta};
use thiserror::Error;
pub mod util;
#[derive(Error, Debug)]
pub enum ProviderError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Parse error: {0}")]
    Parse(String),
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}
pub fn system_time_to_epoch_seconds(t: std::time::SystemTime) -> Option<i64> {
    t.duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
}
#[derive(Debug, Clone)]
pub struct UsageEvent {
    pub timestamp: String,
    pub model: String,
    /// Provider model calls represented by this aggregate event.
    pub turn_count: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_input_tokens: u64,
    pub cache_creation_input_tokens: u64,
    pub usage_hash: Option<String>,
    /// Recorded USD cost. `cost_is_estimate` distinguishes SDK arithmetic
    /// (Pi) from service-reported amounts (e.g. Grok `costUsdTicks`).
    pub cost_usd: Option<f64>,
    /// True for SDK-calculated estimates (Pi); false for service-reported costs.
    pub cost_is_estimate: bool,
}
pub struct ParsedSession {
    pub meta: SessionMeta,
    pub messages: Vec<Message>,
    pub content_text: String,
    /// Number of per-line / per-record parse warnings (malformed JSONL lines,
    /// JSON fields that couldn't be decoded, etc.) encountered while parsing
    /// this session. File-level failures (can't open, file-wide JSON damage)
    /// are surfaced as `Err` instead. Zero when the parser hasn't been wired
    /// for per-record counting yet.
    pub parse_warning_count: u32,
    /// Conversation IDs of subagents this session explicitly invoked.
    ///
    /// Populated only by providers that surface structured parent→child links
    /// in the transcript itself (today: Antigravity's `INVOKE_SUBAGENT` step
    /// type). `db/sync.rs::upsert_session_on` uses this to back-fill
    /// `parent_id` / `is_sidechain` / inherited project metadata on already-
    /// indexed child rows. Empty for every other provider.
    pub child_session_ids: Vec<String>,
    /// Authoritative usage events when transcript display follows only one
    /// branch or usage is emitted outside messages.
    pub usage_events: Vec<UsageEvent>,
    /// Provider freshness value for the source at parse time.
    /// 0 means "unknown" — the indexer treats that as "always reparse".
    /// Most JSONL providers store epoch seconds; providers with multi-file
    /// sources may store a tighter-resolution fingerprint. Used together with
    /// `meta.file_size_bytes` to short-circuit unchanged sources in
    /// `scan_incremental`. Not exposed to the frontend; never read outside the
    /// indexer / sync layer.
    pub source_mtime: i64,
}
