//! DSH (DeepSeek Harness) session-log parser.
//!
//! On-disk format (authoritative spec: `@deepseek-ai/dsh-session` and
//! `@deepseek-ai/dsh-session-persistence-jsonl`):
//!
//! - One session lives in its own directory:
//!   `$DSH_HOME/sessions/<project-key>/<session-id>/session.jsonl[.zstd]`
//!   (`DSH_HOME` defaults to `~/.dsh`). The artifact is zstd-compressed JSONL
//!   when the suffix is `.jsonl.zstd`; uncompressed `.jsonl` is also accepted.
//!   Newer releases persist versioned artifacts instead
//!   (`session.v2.jsonl.zstd`, `session.v3.jsonl.zstd`, …); discovery picks
//!   the highest generation per directory (see `artifact_rank`).
//! - The first record is the immutable session header
//!   `{type:"session", version, id, createdAt, cwd?, parentSession?, origin?, agentPreset?, ...}`.
//!   Headers at version 0–4 share the framing parsed here (`MAX_SUPPORTED_HEADER_VERSION`);
//!   v2+ sessions additionally carry `isSeeded`/`delegationDepth` and a per-record
//!   `surfaceOp: "append"` marker on surface events (the default behavior, ignored).
//! - A seeded (forked) session starts with a copy of its parent's history: the
//!   first `seedLength` events (v0/v1 header) or every event before the last
//!   `session/end-seed` tagged `inherited: true` (v2+). That prefix still renders,
//!   but its usage is the parent's — already counted there — so it is not
//!   counted again.
//! - `compaction/prune` is a shadow-price row metering the node that the
//!   `surfaceOp: replace` event right after it rewrites; it is log-only.
//! - v4 lifts `tool/result` out of its `tool-result` wrapper block: the message
//!   has `role: "tool"`, the result blocks as its own `content`, and
//!   `toolCallId` / `isError` beside them.
//! - v2+ sessions never emit `assistant/chunk` rows: a model call that committed
//!   no surface message is recorded as `assistant/attempt`, whose embedded
//!   stream carries no surfaced text; its streamed usage chunk still counts
//!   (the call was billed).
//! - PTC (`run_code`) executes inner tool calls; each one is logged as a
//!   `tool/ptc-dispatch-start` + `tool/ptc-dispatch` pair (`tool/code-dispatch*`
//!   in v2) keyed by `subCallId`, and surfaces as its own Tool message after the
//!   `run_code` call that ran it.
//! - `system/message` carries the session's system prompt and v4 `developer/message`
//!   the tool-availability changes. Both are dropped like the other
//!   system-injected context dumps: harness context, not conversation.
//! - `deliverables/presented` lists files the harness presented to the user;
//!   it surfaces as a tagged System line following the subagent-report convention.
//! - A `turn/end` whose reason is not `completed` surfaces as a tagged status
//!   line (`[turn_failed]`, `[turn_cancelled]`, `[turn_interrupted]`,
//!   `[turn_blocked]`, `[turn_max_tokens]`, or `[turn_ended] <kind>` for a
//!   plugin-defined reason); a fork seed's `forked` closer is boundary
//!   bookkeeping and stays silent. Each `llm/retry` surfaces as a `[retry]`
//!   line (`llm/retry-started` only marks the wait ending).
//! - A user slash command is a `command/run` + `command/done` pair keyed by
//!   `commandId`: the run renders as command input (`/<name><args>`), the
//!   outcome text as command output.
//! - Delegation links: `subagent/catalog` (every delegated child, appended
//!   while the delegating tool runs) and `tool-workflow/agent-start` (a
//!   workflow agent's label) name the child session id. DSH runs one tool at a
//!   time, so the child belongs to the single open Agent-category tool call;
//!   its id and label land in that Tool message's
//!   `structured.childConversationIds` / `childPrompts`. Any other open-call
//!   count leaves the child unlinked (logged) — a format migration appends
//!   missing catalog facts after the final turn, where no call is open.
//! - Image blocks reference content-addressed attachments
//!   (`attachment.attachmentId: "sha256:<hex>"`) stored at
//!   `$DSH_HOME/attachments/v1/objects/<hex[..2]>/<hex>`; an existing object
//!   renders as `[Image: source: <path>]`, anything else as `[Image]`. A
//!   user-attached file block renders as `[File: <name>]`.
//! - Token usage also comes from `compaction/summary.data.usage` (the
//!   summarization call, attributed to its own `model`).
//! - Title precedence: a delegated session's descriptor label, then the latest
//!   non-fallback `session/title` (LLM or user-assigned), then the first user
//!   message, then DSH's `fallback` title (a few leading prompt words).
//! - Everything else in DSH's known event vocabulary (approval, feedback,
//!   hooks, teams, schedules, workflow lifecycle, image offload, delivery
//!   watermarks, …) is log-only.
//! - Every following record is a session event `{type, seq, time, data}` or a
//!   packed chunk row (`text-chunks` / `reasoning-chunks` / `tool-call-chunks`)
//!   that replays raw stream deltas in one storage line.
//! - The conversation surface comes from `user/message`, `assistant/message`,
//!   `tool/call` + `tool/result`, the PTC dispatch pairs, and the command
//!   pairs; the status lines, delegation links, titles and usage listed above
//!   are read from their own events. Every other event is log-only and never contributes to the
//!   transcript.
//!
//! Surface mapping:
//! - `user/message` whose `source.kind` is `"user"` becomes a User message.
//!   Workspace-instruction dumps (`source.kind == "agent-instructions"`) and
//!   any producer's context dump (`form` of `snapshot`, `instructions`,
//!   `catalog` or `recall`) are system-injected context, not conversation —
//!   the DSH GUI collapses them, so we drop them. A `session-reference`
//!   recall keeps only the referenced sessions' labels, as a
//!   `[session_reference]` line. Every other surfaced
//!   user-role message (approval-policy changes, goal rounds, relayed agent
//!   messages, cron notices, …) renders as a System line.
//! - `assistant/message` blocks: `text` → Assistant message (flushed around
//!   tool calls), `reasoning` → System `[thinking]` line (Claude convention),
//!   `tool-call` → Tool message with metadata, `image` → image marker.
//! - `tool/result` content is attached to the Tool message whose `callId` the
//!   `assistant/message` (or `tool/call`) surfaced; an orphan result creates a
//!   standalone Tool message.
//! - A compaction checkpoint (`user/message` from the `compact` producer)
//!   renders as a `[context_compacted]` System line carrying its summary.
//! - The creation-time `agentPreset` and later `agent-preset/selected` commits
//!   fold into `SessionMeta.variant_name`; the later committed selection wins.
//! - Usage (`assistant/message.usage`) is attached to the event's last
//!   non-System message, mirroring the Claude provider; a thinking-only step
//!   still gets a placeholder so accounting is never silently dropped.
//!
//! Robustness:
//! - A torn final record (no trailing newline) or a torn final zstd frame is a
//!   crash artifact; DSH's own scanner keeps the complete records before it, so
//!   do we (no parse warning). A read failure anywhere else keeps the records
//!   read so far and counts a parse warning.
//! - Malformed lines and unknown *required* event types (no `ignorable: true`)
//!   are logged and counted into `parse_warning_count` so the UI shows the ⚠
//!   badge instead of rendering a silently wrong transcript. Unknown ignorable
//!   rows are dropped silently, as the spec intends.
//! - A step whose stream never assembled an `assistant/message` (interrupted
//!   mid-stream) is reconstructed from its buffered chunks at `step/end`
//!   (or end of file), so crash-orphaned steps still show their partial text.
//! - The transcript keeps the complete history. A `surfaceOp: replace` event
//!   rewrites only the model's context: the nodes it shadows stay in place,
//!   its own messages appear where it was logged, and a replacement
//!   `tool/result` (an output trimmed for the model) never overwrites the
//!   result it shadows.
//!
//! Token usage rides `ParsedSession::usage_events` (one row per billed model
//! call: `assistant/message`, `assistant/attempt`, `compaction/summary`);
//! per-message `token_usage` is attached for display.
//! An event without its own model falls back to the latest routed request
//! model (`request/context`, `request/header`), then the session-level model;
//! a row that still lacks a model (or a timestamp) is skipped as a counted
//! parse warning, never silently.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::models::{Message, MessageRole, Provider, SessionMeta, TokenUsage};
use crate::provider::util::{UsageKeys, epoch_ms_to_rfc3339, session_title, token_usage_from};
use crate::provider::{ParsedSession, ProviderError, UsageEvent, system_time_to_epoch_seconds};
use crate::tool_metadata::{
    ToolCallFacts, ToolResultFacts, build_tool_metadata, enrich_tool_metadata,
};

/// DSH `assistant/message.usage` field paths (camelCase, disjoint counts).
const DSH_USAGE_KEYS: UsageKeys = UsageKeys {
    input: &["inputTokens"],
    output: &["outputTokens"],
    cache_read: &["cacheReadTokens"],
    cache_write: &["cacheWriteTokens"],
};

/// Highest session-header `version` whose format changes this parser handles
/// (see the module docs). Newer generations still parse best-effort but count
/// a warning so the UI badges them for review.
const MAX_SUPPORTED_HEADER_VERSION: i64 = 4;

const MISSING: Value = Value::Null;

#[derive(serde::Deserialize)]
struct DshHeader {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    version: Option<i64>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default, rename = "createdAt")]
    created_at: Option<i64>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default, rename = "parentSession")]
    parent_session: Option<String>,
    #[serde(default)]
    origin: Option<String>,
    #[serde(default, rename = "agentPreset")]
    agent_preset: Option<String>,
    /// v0/v1 seeded sessions: how many leading events are inherited.
    #[serde(default, rename = "seedLength")]
    seed_length: Option<u64>,
}

/// Buffered stream deltas for one step whose `assistant/message` never
/// assembled (interrupted stream). Keyed by stream block index so blocks keep
/// their relative order when flushed.
#[derive(Default)]
struct StepChunkBuf {
    text: BTreeMap<usize, String>,
    reasoning: BTreeMap<usize, String>,
    /// Block index → (call id, tool name, joined raw arguments).
    tool_calls: BTreeMap<usize, (String, Option<String>, String)>,
    /// Last streamed usage chunk for the step. The assembled message's own
    /// usage supersedes it (the buffer is dropped on assembly), so this only
    /// feeds interrupted steps at flush — without it their tokens vanish.
    usage: Option<TokenUsage>,
    /// Timestamp of that usage chunk's row, for the usage event's bucket.
    usage_timestamp: Option<String>,
}

#[derive(Default)]
struct ParseState {
    messages: Vec<Message>,
    content_parts: Vec<String>,
    parse_warning_count: u32,
    /// `toolCallId` → index into `messages` for the surfaced Tool message.
    tool_by_call_id: HashMap<String, usize>,
    /// Call ids whose result is already shown; a replacement result for one
    /// of them (an output trimmed for the model) leaves it intact.
    tool_results: HashSet<String>,
    /// Latest LLM-generated or user-assigned `session/title`.
    latest_title: Option<String>,
    /// DSH's deterministic `fallback` title (a few leading prompt words).
    fallback_title: Option<String>,
    first_user_text: Option<String>,
    /// `subagent/descriptor.label`: the delegation name the parent chose.
    /// A delegated session is never LLM-titled, so this is its display name.
    descriptor_label: Option<String>,
    last_event_time_ms: Option<i64>,
    model: Option<String>,
    /// Effective agent preset. A committed `agent-preset/selected` event
    /// overrides the immutable creation-time header value.
    agent_preset: Option<String>,
    /// Chunk deltas per (turn, step), dropped once the step's
    /// `assistant/message` arrives or flushed at `step/end` when it never does.
    chunk_bufs: HashMap<(u32, u32), StepChunkBuf>,
    /// Steps whose `assistant/message` already assembled; late chunk rows for
    /// them are ignored so an out-of-order log cannot duplicate their text.
    assembled_steps: HashSet<(u32, u32)>,
    /// One row per `assistant/message` event that reports usage.
    usage_events: Vec<UsageEvent>,
    /// First seq after a v0/v1 header's inherited prefix, until reached.
    seed_cut: Option<u64>,
    /// `$DSH_HOME/attachments/v1/objects`, derived from the log's location.
    attachment_objects: Option<PathBuf>,
    /// Model of the latest routed request (`request/context`,
    /// `request/header`): what a usage row without its own model billed.
    request_model: Option<String>,
    /// Tool calls started (`tool/call`, PTC dispatch start), not yet settled.
    open_tool_calls: Vec<String>,
    /// Linked child session id → (Tool message index, position in that
    /// message's `childConversationIds`).
    child_links: HashMap<String, (usize, usize)>,
}

impl ParseState {
    fn push_user(&mut self, text: String, timestamp: Option<String>) {
        if self.first_user_text.is_none() {
            self.first_user_text = Some(text.clone());
        }
        self.content_parts.push(text.clone());
        self.messages.push(Message {
            timestamp,
            ..Message::user(text)
        });
    }

    fn push_assistant(&mut self, text: String, model: Option<String>, timestamp: Option<String>) {
        self.content_parts.push(text.clone());
        self.messages.push(Message {
            timestamp,
            model,
            ..Message::assistant(text)
        });
    }

    fn note_warning(&mut self) {
        self.parse_warning_count = self.parse_warning_count.saturating_add(1);
    }

    /// Record one billed model call. `model` falls back to the latest routed
    /// request model, then the session model; a row that still has no model
    /// (or no timestamp to bucket by) is skipped as a counted warning.
    fn push_usage_event(
        &mut self,
        usage: &TokenUsage,
        model: Option<String>,
        timestamp: Option<&str>,
    ) {
        let model = model
            .or_else(|| self.request_model.clone())
            .or_else(|| self.model.clone());
        match (timestamp, model) {
            (Some(timestamp), Some(model)) => self.usage_events.push(UsageEvent {
                timestamp: timestamp.to_string(),
                model,
                turn_count: 1,
                input_tokens: u64::from(usage.input_tokens),
                output_tokens: u64::from(usage.output_tokens),
                cache_read_input_tokens: u64::from(usage.cache_read_input_tokens),
                cache_creation_input_tokens: u64::from(usage.cache_creation_input_tokens),
                usage_hash: None,
                cost_is_estimate: false,
                cost_usd: None,
            }),
            _ => {
                log::warn!("skipping DSH usage without a timestamp or model");
                self.note_warning();
            }
        }
    }

    /// Everything parsed so far is the parent history a seeded session
    /// inherited. Its usage is counted on the parent, so drop it here —
    /// from the per-message display too, since a session without usage
    /// events falls back to message usage for its stats.
    fn drop_inherited_usage(&mut self) {
        self.usage_events.clear();
        for message in &mut self.messages {
            message.token_usage = None;
        }
        for buf in self.chunk_bufs.values_mut() {
            buf.usage = None;
        }
    }
}

/// Open a session artifact, transparently decompressing zstd frames when the
/// file name carries the `.zstd` suffix.
fn open_log_reader(path: &Path, file: File) -> Result<Box<dyn BufRead>, ProviderError> {
    let is_zstd = path.extension().and_then(|e| e.to_str()) == Some("zstd");
    if is_zstd {
        let decoder = zstd::stream::read::Decoder::new(BufReader::new(file))?;
        Ok(Box::new(BufReader::new(decoder)))
    } else {
        Ok(Box::new(BufReader::new(file)))
    }
}

/// Consume every record after the header line, dispatching surface events
/// into `state`. Returns `None` when the file is unusable (unreadable stream,
/// missing/malformed header); a torn final record without a trailing newline
/// is ignored like DSH's own scanner does.
fn scan_records(
    mut reader: Box<dyn BufRead>,
    path: &Path,
    state: &mut ParseState,
) -> Option<DshHeader> {
    let mut buffer: Vec<u8> = Vec::new();
    let mut header: Option<DshHeader> = None;
    let mut line_no = 0usize;
    loop {
        buffer.clear();
        let n = match reader.read_until(b'\n', &mut buffer) {
            Ok(n) => n,
            // The final zstd frame was cut mid-write: a crash artifact. The
            // complete records before it stand, as in DSH's own reader.
            Err(error) if header.is_some() && error.kind() == ErrorKind::UnexpectedEof => {
                log::debug!("DSH session '{}' ends in a torn frame", path.display());
                break;
            }
            Err(error) => {
                log::warn!("failed to read DSH session '{}': {error}", path.display());
                header.as_ref()?;
                // Keep what was read, flagged: the rest is unreadable.
                state.note_warning();
                break;
            }
        };
        if n == 0 {
            break;
        }
        if buffer.last() != Some(&b'\n') {
            // Torn tail: the log was cut mid-write. Not a parse warning.
            break;
        }
        line_no += 1;
        let line = match std::str::from_utf8(&buffer[..buffer.len() - 1]) {
            Ok(line) => line,
            Err(error) => {
                log::warn!(
                    "skipping non-UTF-8 DSH record at line {line_no} in '{}': {error}",
                    path.display()
                );
                state.note_warning();
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        if header.is_none() {
            match serde_json::from_str::<DshHeader>(line) {
                Ok(parsed) if parsed.kind == "session" => {
                    if parsed
                        .version
                        .is_some_and(|v| v > MAX_SUPPORTED_HEADER_VERSION)
                    {
                        log::warn!(
                            "DSH session '{}' has format version {:?}; tested up to {MAX_SUPPORTED_HEADER_VERSION} — parsing best-effort",
                            path.display(),
                            parsed.version
                        );
                        state.note_warning();
                    }
                    state.seed_cut = parsed.seed_length.filter(|length| *length > 0);
                    header = Some(parsed);
                }
                Ok(parsed) => {
                    log::warn!(
                        "first DSH record of '{}' is not a session header (type '{}')",
                        path.display(),
                        parsed.kind
                    );
                    return None;
                }
                Err(error) => {
                    log::warn!(
                        "malformed DSH header at line {line_no} in '{}': {error}",
                        path.display()
                    );
                    return None;
                }
            }
            continue;
        }
        let record: Value = match serde_json::from_str(line) {
            Ok(record) => record,
            Err(error) => {
                log::warn!(
                    "skipping malformed DSH record at line {line_no} in '{}': {error}",
                    path.display()
                );
                state.note_warning();
                continue;
            }
        };
        handle_record(&record, state);
    }
    header
}

fn handle_record(record: &Value, state: &mut ParseState) {
    let Some(event_type) = record.get("type").and_then(Value::as_str) else {
        log::warn!("skipping DSH record without a type tag");
        state.note_warning();
        return;
    };
    if let Some(time) = record.get("time").and_then(Value::as_i64) {
        state.last_event_time_ms = Some(time);
    }
    let timestamp = record
        .get("time")
        .and_then(Value::as_i64)
        .and_then(epoch_ms_to_rfc3339);
    let data = record.get("data").unwrap_or(&MISSING);
    let seq = record.get("seq").and_then(Value::as_u64);
    if let (Some(cut), Some(seq)) = (state.seed_cut, seq)
        && seq >= cut
    {
        state.seed_cut = None;
        state.drop_inherited_usage();
    }
    match event_type {
        "session/title" => {
            if let Some(title) = data.get("title").and_then(Value::as_str)
                && !title.trim().is_empty()
            {
                if data.pointer("/source/kind").and_then(Value::as_str) == Some("fallback") {
                    state.fallback_title = Some(title.to_string());
                } else {
                    state.latest_title = Some(title.to_string());
                }
            }
        }
        "turn/end" => handle_turn_end(data, state, timestamp),
        "command/run" => handle_command_run(data, state, timestamp),
        "command/done" => handle_command_done(data, state, timestamp),
        "llm/retry" => handle_llm_retry(data, state, timestamp),
        // The routed model of the request that follows; a usage row without
        // its own model was billed against it.
        "request/context" => {
            if let Some(model) = data.get("model").and_then(Value::as_str) {
                state.request_model = Some(model.to_string());
            }
        }
        "request/header" => {
            if let Some(model) = data.pointer("/header/config/model").and_then(Value::as_str) {
                state.request_model = Some(model.to_string());
            }
        }
        // The summarization call that produced a compaction checkpoint.
        "compaction/summary" => {
            if let Some(usage) = data
                .get("usage")
                .and_then(|usage| token_usage_from(usage, &DSH_USAGE_KEYS))
            {
                let model = data
                    .get("model")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                state.push_usage_event(&usage, model, timestamp.as_deref());
            }
        }
        // A model call that committed no surface message; its streamed usage
        // (when the provider reported any) was still billed.
        "assistant/attempt" => {
            if let Some(usage) = last_stream_usage(data).filter(|usage| usage.total_tokens() > 0) {
                state.push_usage_event(&usage, None, timestamp.as_deref());
            }
        }
        "subagent/catalog" => {
            if let Some(child_id) = data.get("childId").and_then(Value::as_str) {
                let label = data.get("label").and_then(Value::as_str);
                link_child_session(state, child_id, label);
            }
        }
        "tool-workflow/agent-start" => {
            if let Some(child_id) = data.get("childId").and_then(Value::as_str) {
                let label = data.get("label").and_then(Value::as_str);
                link_child_session(state, child_id, label);
            }
        }
        "tool/ptc-dispatch-start" | "tool/code-dispatch-start" => {
            handle_ptc_dispatch_start(data, state, timestamp);
        }
        "tool/ptc-dispatch" | "tool/code-dispatch" => {
            handle_ptc_dispatch(data, state, timestamp);
        }
        "user/message" => handle_user_message(data, state, timestamp),
        "assistant/message" => handle_assistant_message(data, state, timestamp),
        "tool/call" => handle_tool_call(data, state, timestamp),
        "tool/result" => {
            let replaces =
                record.pointer("/surfaceOp/op").and_then(Value::as_str) == Some("replace");
            handle_tool_result(data, state, timestamp, replaces);
        }
        "assistant/chunk" | "text-chunks" | "reasoning-chunks" | "tool-call-chunks" => {
            handle_chunk_event(event_type, data, state, timestamp);
        }
        // A delegated (subagent) session opens with its descriptor; the
        // `label` is the delegation name the parent chose — the only
        // human-meaningful title such a session ever gets.
        "subagent/descriptor" => {
            if let Some(label) = data
                .get("label")
                .and_then(Value::as_str)
                .filter(|label| !label.trim().is_empty())
            {
                state.descriptor_label = Some(label.to_string());
            }
        }
        // The system prompt and v4 tool-availability changes arrive as
        // surface events, but they are harness context rather than
        // conversation — dropped like the context dumps in user/message.
        "system/message" | "developer/message" => {
            log::debug!("skipping DSH {event_type} context");
        }
        // The last marker tagged `inherited` ends a v2+ seeded session's
        // copy of its parent's history; untagged markers carry no cut.
        "session/end-seed" => {
            if data.get("inherited").and_then(Value::as_bool) == Some(true) {
                state.drop_inherited_usage();
            }
        }
        // Files the harness presented to the user: surface compactly as a
        // tagged System line (subagent-report convention), not conversation.
        "deliverables/presented" => {
            let files: Vec<String> = data
                .get("files")
                .and_then(Value::as_array)
                .map(|files| {
                    files
                        .iter()
                        .filter_map(|file| {
                            let path = file.get("path").and_then(Value::as_str)?;
                            let description = file
                                .get("description")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .trim();
                            if description.is_empty() {
                                Some(path.to_string())
                            } else {
                                Some(format!("{path} — {description}"))
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            if !files.is_empty() {
                state.messages.push(Message {
                    timestamp,
                    ..Message::system(format!("[deliverables]\n{}", files.join("\n")))
                });
            }
        }
        "agent-preset/selected" => {
            if let Some(agent_preset) = data
                .get("agentPreset")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
            {
                state.agent_preset = Some(agent_preset.to_string());
            } else {
                log::warn!("skipping malformed DSH agent-preset/selected event");
                state.note_warning();
            }
        }
        "step/end" => {
            if let (Some(turn), Some(step)) = (
                data.get("turn").and_then(Value::as_u64),
                data.get("step").and_then(Value::as_u64),
            ) {
                flush_step_chunks(state, turn as u32, step as u32);
            }
        }
        // Known log-only event families: boundaries, chunk rows, compaction
        // brackets and shadow prices, approvals, feedback, hooks, teams,
        // schedules, workflow lifecycle, model-facing image offload, and
        // transport/model bookkeeping. None carries surface semantics.
        "turn/start"
        | "step/start"
        | "todo/write"
        | "permission/preset"
        | "sandbox/mode"
        | "approval/policy"
        | "agent/inbox/spliced"
        | "session/title-llm-request"
        | "llm/retry-started"
        | "compaction/start"
        | "compaction/end"
        | "compaction/prune"
        | "image/offload"
        | "approval/requested"
        | "approval/resolved"
        | "approval/asked"
        | "approval/decided"
        | "feedback/record"
        | "feedback/message-put"
        | "feedback/message-delete"
        | "hook/invoked"
        | "hook/result"
        | "team/member"
        | "team/task"
        | "team/message/queued"
        | "team/message/delivered"
        | "schedule/change"
        | "subagent/model-selection-policy"
        | "tool-workflow/run-start"
        | "tool-workflow/run-end"
        | "tool-workflow/agent-end"
        | "workspace/changes"
        | "model/selection"
        | "session-log-deepseek/delivery-accepted"
        | "activity/status"
        | "goal/change"
        | "plan/mode"
        | "question/requested"
        | "question/resolved"
        | "stream/error"
        | "session/created"
        | "session/event"
        | "web/deepseek-search-llm-request" => {}
        unknown => {
            let ignorable = record
                .get("ignorable")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if ignorable {
                log::debug!("skipping ignorable DSH event '{unknown}'");
            } else {
                // A required event we cannot interpret may change the meaning
                // of the surrounding log; surface it as a parse warning rather
                // than rendering a silently wrong transcript.
                log::warn!("skipping unknown required DSH event '{unknown}'");
                state.note_warning();
            }
        }
    }
}

/// The transcript marker for an image block: `[Image: source: <path>]` when
/// its `sha256:` attachment object exists under `objects`, else `[Image]`.
/// Only a 64-digit hex id becomes a path, so a log cannot point elsewhere.
fn image_marker(block: &Value, objects: Option<&Path>) -> String {
    let path = block
        .pointer("/attachment/attachmentId")
        .and_then(Value::as_str)
        .and_then(|id| id.strip_prefix("sha256:"))
        .filter(|hex| hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .zip(objects)
        .map(|(hex, objects)| objects.join(&hex[..2]).join(hex));
    match path {
        Some(path) if path.is_file() => format!("[Image: source: {}]", path.display()),
        Some(path) => {
            log::debug!("DSH image attachment missing: {}", path.display());
            "[Image]".to_string()
        }
        None => "[Image]".to_string(),
    }
}

/// A user-attached file: `[File: <name>]`, or `[File]` when unnamed.
fn file_marker(block: &Value) -> String {
    match block
        .pointer("/attachment/name")
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
    {
        Some(name) => format!("[File: {name}]"),
        None => "[File]".to_string(),
    }
}

/// Extract plain text from a message `content` payload, following the Claude
/// provider's convention of trailing attachment markers (images, files). The
/// payload is normally a `ContentBlock[]` array; a bare string (older or
/// foreign producers) is used verbatim.
fn extract_block_text(content: &Value, objects: Option<&Path>) -> String {
    if let Some(text) = content.as_str() {
        return text.to_string();
    }
    let mut parts = Vec::new();
    let mut attachments = Vec::new();
    if let Some(blocks) = content.as_array() {
        for block in blocks {
            match block.get("type").and_then(Value::as_str).unwrap_or("") {
                "text" => {
                    if let Some(text) = block.get("text").and_then(Value::as_str) {
                        parts.push(text.to_string());
                    }
                }
                "image" => attachments.push(image_marker(block, objects)),
                "file" => attachments.push(file_marker(block)),
                other => {
                    log::debug!("skipping DSH content block '{other}'");
                }
            }
        }
    }
    parts.extend(attachments);
    parts.join("\n")
}

fn handle_user_message(data: &Value, state: &mut ParseState, timestamp: Option<String>) {
    let source_kind = data
        .pointer("/source/kind")
        .and_then(Value::as_str)
        .unwrap_or("");
    let form = data.pointer("/source/form").and_then(Value::as_str);
    // v4 names the compaction producer `compact-checkpoint`; earlier versions
    // attribute it to the `compact` plugin.
    let is_checkpoint = source_kind == "compact-checkpoint"
        || (source_kind == "plugin"
            && data.pointer("/source/plugin").and_then(Value::as_str) == Some("compact"));
    let text = data
        .get("content")
        .map(|content| extract_block_text(content, state.attachment_objects.as_deref()))
        .unwrap_or_default();
    if text.trim().is_empty() {
        return;
    }
    match source_kind {
        // Direct human prompts are the user's own words.
        "user" => state.push_user(text, timestamp),
        // System-injected context dumps — workspace instructions, runtime
        // snapshots, skill/tool catalogs, relayed or recalled context — are
        // not conversation; the DSH UI collapses them, so do we. The dump
        // shape is identified by its `form`, not the producer `kind`
        // (`plugin`, `runtime-context`, `skill-catalog`, … all qualify).
        // A cross-session recall: the referenced sessions' captured history
        // is context for the model, but which sessions the user referenced is
        // part of the conversation — name them, drop the snapshot.
        "session-reference" => {
            let labels: Vec<&str> = data
                .pointer("/source/references")
                .and_then(Value::as_array)
                .map(|references| {
                    references
                        .iter()
                        .filter_map(|reference| {
                            reference
                                .get("label")
                                .and_then(Value::as_str)
                                .filter(|label| !label.trim().is_empty())
                                .or_else(|| reference.get("sessionId").and_then(Value::as_str))
                        })
                        .collect()
                })
                .unwrap_or_default();
            if labels.is_empty() {
                log::warn!("skipping DSH session reference without referenced sessions");
                state.note_warning();
            } else {
                state.messages.push(Message {
                    timestamp,
                    ..Message::system(format!("[session_reference]\n{}", labels.join("\n")))
                });
            }
        }
        "agent-instructions" => {
            log::debug!("skipping DSH agent-instructions user message");
        }
        // A background subagent's relayed report. The first block is DSH's
        // boilerplate ("Background subagent <id> reported:") — drop it and
        // render the report body as a tagged, collapsible system row.
        "subagent-report" => {
            let body = match text.split_once('\n') {
                Some((first, rest)) if first.starts_with("Background subagent") => rest.trim(),
                _ => text.trim(),
            };
            if !body.is_empty() {
                state.messages.push(Message {
                    timestamp,
                    ..Message::system(format!("[subagent_report] {body}"))
                });
            }
        }
        // The settle notice: boilerplate ("Background subagent <id>
        // finished…" + "Its closing message:") wraps the child's closing
        // report — strip the wrapper, tag the report.
        "subagent-settled" => {
            let mut body = text.as_str();
            if let Some((first, rest)) = body.split_once('\n')
                && first.starts_with("Background subagent")
            {
                body = rest;
            }
            let body = body.trim_start();
            let body = body
                .strip_prefix("Its closing message:")
                .unwrap_or(body)
                .trim();
            if !body.is_empty() {
                state.messages.push(Message {
                    timestamp,
                    ..Message::system(format!("[subagent_settled] {body}"))
                });
            }
        }
        // A compaction checkpoint: DSH frames the summary between
        // `<compacted-summary>` tags behind a model-facing preamble; show
        // just the summary under the shared compaction marker.
        _ if is_checkpoint => {
            let summary = text
                .split_once("<compacted-summary>")
                .and_then(|(_, rest)| rest.split_once("</compacted-summary>"))
                .map_or(text.as_str(), |(summary, _)| summary)
                .trim();
            state.messages.push(Message {
                timestamp,
                ..Message::system(format!("[context_compacted]\n{summary}"))
            });
        }
        // System-injected context dumps — workspace instructions, runtime
        // snapshots, skill/tool catalogs, recalled context — are not
        // conversation; the DSH UI collapses them, so do we. The dump shape is
        // identified by its `form`, not the producer `kind` (`plugin`,
        // `runtime-context`, `skill-catalog`, … all qualify).
        // `relay` is deliberately absent: `subagent-report` (handled above) and
        // `coordinator` both relay real instructions, which are conversation.
        _ if matches!(
            form,
            Some("snapshot") | Some("instructions") | Some("catalog") | Some("recall")
        ) =>
        {
            log::debug!("skipping DSH {source_kind} {form:?} context dump");
        }
        // Everything else that reaches the surface (policy changes, goal
        // rounds, notices, compaction checkpoints, …) renders as a system
        // line.
        _ => {
            state.messages.push(Message {
                timestamp,
                ..Message::system(text)
            });
        }
    }
}

/// Parse a raw arguments JSON string into a `Value` for tool metadata, or
/// `None` when the model produced malformed JSON.
fn parse_tool_arguments(raw: &str) -> Option<Value> {
    serde_json::from_str::<Value>(raw).ok()
}

fn push_tool_message(
    state: &mut ParseState,
    raw_name: &str,
    arguments_raw: &str,
    call_id: Option<&str>,
    timestamp: Option<String>,
) {
    let metadata = build_tool_metadata(ToolCallFacts {
        provider: Provider::Dsh,
        raw_name,
        input: parse_tool_arguments(arguments_raw).as_ref(),
        call_id,
        assistant_id: None,
    });
    let canonical_name = metadata.canonical_name.clone();
    let idx = state.messages.len();
    state.messages.push(Message {
        timestamp,
        tool_name: Some(canonical_name),
        tool_input: Some(arguments_raw.to_string()),
        tool_metadata: Some(metadata),
        ..Message::new(MessageRole::Tool, String::new())
    });
    if let Some(call_id) = call_id {
        state.tool_by_call_id.insert(call_id.to_string(), idx);
    }
}

fn handle_assistant_message(data: &Value, state: &mut ParseState, timestamp: Option<String>) {
    let Some(message) = data.get("message") else {
        return;
    };
    let model = message
        .pointer("/source/model")
        .and_then(Value::as_str)
        .map(str::to_string);
    if state.model.is_none() {
        state.model = model.clone();
    }
    let usage = data
        .get("usage")
        .and_then(|usage| token_usage_from(usage, &DSH_USAGE_KEYS));
    let turn_start = state.messages.len();
    let mut text_parts: Vec<String> = Vec::new();
    let mut images: Vec<String> = Vec::new();
    if let Some(blocks) = message.get("content").and_then(Value::as_array) {
        for block in blocks {
            match block.get("type").and_then(Value::as_str).unwrap_or("") {
                "reasoning" => {
                    if let Some(text) = block.get("text").and_then(Value::as_str)
                        && !text.trim().is_empty()
                    {
                        state.messages.push(Message {
                            timestamp: timestamp.clone(),
                            ..Message::system(format!("[thinking]\n{text}"))
                        });
                    }
                }
                "text" => {
                    if let Some(text) = block.get("text").and_then(Value::as_str)
                        && !text.trim().is_empty()
                    {
                        text_parts.push(text.to_string());
                    }
                }
                "tool-call" => {
                    if !text_parts.is_empty() {
                        let text = text_parts.join("\n");
                        state.push_assistant(text, model.clone(), timestamp.clone());
                        text_parts.clear();
                    }
                    let name = block.get("name").and_then(Value::as_str).unwrap_or("tool");
                    let call_id = block.get("id").and_then(Value::as_str);
                    // A tool/call event may already have surfaced this call
                    // (out-of-order log); don't duplicate the Tool message.
                    if call_id.is_some_and(|id| state.tool_by_call_id.contains_key(id)) {
                        continue;
                    }
                    let arguments_raw =
                        block.get("arguments").and_then(Value::as_str).unwrap_or("");
                    push_tool_message(state, name, arguments_raw, call_id, timestamp.clone());
                }
                "image" => images.push(image_marker(block, state.attachment_objects.as_deref())),
                other => {
                    log::warn!("skipping unknown DSH assistant content block '{other}'");
                    state.note_warning();
                }
            }
        }
    }
    text_parts.extend(images);
    if !text_parts.is_empty() {
        state.push_assistant(text_parts.join("\n"), model.clone(), timestamp.clone());
    }
    if let Some(usage) = usage {
        state.push_usage_event(&usage, model.clone(), timestamp.as_deref());
        // Attach usage to the event's last non-System message so accounting
        // is never silently dropped; a thinking-only step gets a placeholder.
        if let Some(last) = state.messages[turn_start..]
            .iter_mut()
            .filter(|message| message.role != MessageRole::System)
            .last()
        {
            last.token_usage = Some(usage);
            if last.model.as_deref().map(str::is_empty).unwrap_or(true) {
                last.model = model.clone();
            }
            if last.timestamp.is_none() {
                last.timestamp = timestamp.clone();
            }
        } else {
            state.messages.push(Message {
                timestamp: timestamp.clone(),
                token_usage: Some(usage),
                model: model.clone(),
                ..Message::assistant(String::new())
            });
        }
    }
    // The assembled message supersedes the step's raw chunks.
    if let (Some(turn), Some(step)) = (
        data.get("turn").and_then(Value::as_u64),
        data.get("step").and_then(Value::as_u64),
    ) {
        let key = (turn as u32, step as u32);
        state.chunk_bufs.remove(&key);
        state.assembled_steps.insert(key);
    }
}

fn handle_tool_call(data: &Value, state: &mut ParseState, timestamp: Option<String>) {
    let Some(call_id) = data.get("callId").and_then(Value::as_str) else {
        return;
    };
    state.open_tool_calls.push(call_id.to_string());
    if state.tool_by_call_id.contains_key(call_id) {
        // Already surfaced through the step's assistant/message blocks.
        return;
    }
    let name = data.get("name").and_then(Value::as_str).unwrap_or("tool");
    let arguments_raw = data.get("arguments").and_then(Value::as_str).unwrap_or("");
    push_tool_message(state, name, arguments_raw, Some(call_id), timestamp);
}

/// `replaces`: the record is a surface replacement of an earlier result.
fn handle_tool_result(
    data: &Value,
    state: &mut ParseState,
    timestamp: Option<String>,
    replaces: bool,
) {
    let Some(message) = data.get("message") else {
        return;
    };
    // v4 results are `role: "tool"` messages carrying the result directly;
    // earlier versions wrap it in the message's single `tool-result` block.
    let result = if message.get("role").and_then(Value::as_str) == Some("tool") {
        message
    } else {
        message.pointer("/content/0").unwrap_or(&MISSING)
    };
    let call_id = message
        .pointer("/source/callId")
        .and_then(Value::as_str)
        .or_else(|| result.get("toolCallId").and_then(Value::as_str));
    if let Some(call_id) = call_id
        && !state.tool_results.insert(call_id.to_string())
        && replaces
    {
        return;
    }
    let is_error = result
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let result_text = result
        .get("content")
        .map(|content| extract_block_text(content, state.attachment_objects.as_deref()))
        .unwrap_or_default();
    settle_tool_call(
        state,
        call_id,
        result_text,
        is_error,
        timestamp,
        OrphanCall::default(),
    );
}

/// What an orphan result knows about the call it settles.
#[derive(Default)]
struct OrphanCall<'a> {
    name: Option<&'a str>,
    arguments: Option<String>,
}

/// Attach a result to the Tool message its `call_id` surfaced and close the
/// call. A result whose call never surfaced (e.g. the model call was
/// interrupted before its message assembled) becomes a standalone Tool
/// message built from `orphan`.
fn settle_tool_call(
    state: &mut ParseState,
    call_id: Option<&str>,
    result_text: String,
    is_error: bool,
    timestamp: Option<String>,
    orphan: OrphanCall<'_>,
) {
    if let Some(call_id) = call_id {
        state.open_tool_calls.retain(|open| open != call_id);
    }
    let result_facts = ToolResultFacts {
        is_error: Some(is_error),
        ..ToolResultFacts::default()
    };
    if let Some(call_id) = call_id
        && let Some(&idx) = state.tool_by_call_id.get(call_id)
    {
        if !result_text.is_empty() {
            state.messages[idx].content = result_text;
        }
        if let Some(metadata) = state.messages[idx].tool_metadata.as_mut() {
            enrich_tool_metadata(metadata, result_facts);
        }
        return;
    }
    let input = orphan.arguments.as_deref().and_then(parse_tool_arguments);
    let mut metadata = build_tool_metadata(ToolCallFacts {
        provider: Provider::Dsh,
        raw_name: orphan.name.unwrap_or("tool"),
        input: input.as_ref(),
        call_id,
        assistant_id: None,
    });
    enrich_tool_metadata(&mut metadata, result_facts);
    let canonical_name = metadata.canonical_name.clone();
    state.messages.push(Message {
        timestamp,
        tool_name: Some(canonical_name),
        tool_input: orphan.arguments,
        tool_metadata: Some(metadata),
        ..Message::new(MessageRole::Tool, result_text)
    });
}

/// A PTC sub-call started inside `run_code`: its own Tool message, keyed by
/// `subCallId`. Arguments are logged as a JSON object, not a raw string.
fn handle_ptc_dispatch_start(data: &Value, state: &mut ParseState, timestamp: Option<String>) {
    let Some(sub_call_id) = data.get("subCallId").and_then(Value::as_str) else {
        log::warn!("skipping DSH PTC dispatch start without a subCallId");
        state.note_warning();
        return;
    };
    state.open_tool_calls.push(sub_call_id.to_string());
    if state.tool_by_call_id.contains_key(sub_call_id) {
        return;
    }
    let name = data.get("name").and_then(Value::as_str).unwrap_or("tool");
    let arguments = data
        .get("arguments")
        .map(Value::to_string)
        .unwrap_or_default();
    push_tool_message(state, name, &arguments, Some(sub_call_id), timestamp);
}

/// A settled PTC sub-call: attach its result to the sub-call's Tool message.
fn handle_ptc_dispatch(data: &Value, state: &mut ParseState, timestamp: Option<String>) {
    let Some(sub_call_id) = data.get("subCallId").and_then(Value::as_str) else {
        log::warn!("skipping DSH PTC dispatch without a subCallId");
        state.note_warning();
        return;
    };
    let is_error = data
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let result_text = data
        .get("content")
        .map(|content| extract_block_text(content, state.attachment_objects.as_deref()))
        .unwrap_or_default();
    let orphan = OrphanCall {
        name: data.get("name").and_then(Value::as_str),
        arguments: data.get("arguments").map(Value::to_string),
    };
    settle_tool_call(
        state,
        Some(sub_call_id),
        result_text,
        is_error,
        timestamp,
        orphan,
    );
}

/// Link a delegated child session to the Tool message that spawned it: the
/// single open Agent-category call (DSH runs one tool at a time). A known
/// child only refreshes its label — `tool-workflow/agent-start` names a
/// workflow agent its catalog entry left unlabeled.
fn link_child_session(state: &mut ParseState, child_id: &str, label: Option<&str>) {
    let label = label.map(str::trim).filter(|label| !label.is_empty());
    if let Some(&(idx, position)) = state.child_links.get(child_id) {
        if let Some(label) = label
            && let Some(prompts) = state.messages[idx]
                .tool_metadata
                .as_mut()
                .and_then(|metadata| metadata.structured.as_mut())
                .and_then(|structured| structured.get_mut("childPrompts"))
                .and_then(Value::as_array_mut)
            && let Some(slot) = prompts.get_mut(position)
        {
            *slot = Value::String(label.to_string());
        }
        return;
    }
    let candidates: Vec<usize> = state
        .open_tool_calls
        .iter()
        .filter_map(|call_id| state.tool_by_call_id.get(call_id).copied())
        .filter(|&idx| state.messages[idx].tool_name.as_deref() == Some("Agent"))
        .collect();
    let idx = match candidates[..] {
        [idx] => idx,
        // A format migration appends missing catalog facts after the final
        // turn, where no call is open; those children stay unlinked.
        [] => {
            log::debug!("DSH child session {child_id} has no open delegating tool call");
            return;
        }
        _ => {
            log::warn!(
                "DSH child session {child_id} has {} open delegating tool calls; leaving it unlinked",
                candidates.len()
            );
            return;
        }
    };
    let Some(metadata) = state.messages[idx].tool_metadata.as_mut() else {
        return;
    };
    let structured = metadata
        .structured
        .get_or_insert_with(|| Value::Object(serde_json::Map::new()));
    let Some(object) = structured.as_object_mut() else {
        log::warn!("DSH delegating tool metadata is not an object; leaving {child_id} unlinked");
        return;
    };
    let Some(ids) = object
        .entry("childConversationIds")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
    else {
        return;
    };
    ids.push(Value::String(child_id.to_string()));
    let position = ids.len() - 1;
    let Some(prompts) = object
        .entry("childPrompts")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
    else {
        return;
    };
    // Prompts stay positionally aligned with the ids.
    prompts.resize(position, Value::String(String::new()));
    prompts.push(Value::String(label.unwrap_or("").to_string()));
    state
        .child_links
        .insert(child_id.to_string(), (idx, position));
}

/// The last usage chunk a model attempt streamed.
fn last_stream_usage(data: &Value) -> Option<TokenUsage> {
    data.get("stream")?
        .as_array()?
        .iter()
        .rev()
        .filter_map(|record| record.get("chunk"))
        .filter(|chunk| chunk.get("type").and_then(Value::as_str) == Some("usage"))
        .find_map(|chunk| {
            chunk
                .get("usage")
                .and_then(|usage| token_usage_from(usage, &DSH_USAGE_KEYS))
        })
}

/// A user slash command (`/compact`, `/plan …`, a permission switch, …) as
/// the command line the user issued. `args` is the verbatim raw input,
/// separator included; it is absent when a domain event owns the input.
fn handle_command_run(data: &Value, state: &mut ParseState, timestamp: Option<String>) {
    let Some(name) = data
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
    else {
        log::warn!("skipping DSH command/run without a command name");
        state.note_warning();
        return;
    };
    let args = data.get("args").and_then(Value::as_str).unwrap_or("");
    let line = format!("/{name}{args}").trim_end().to_string();
    state.content_parts.push(line.clone());
    state.messages.push(Message {
        timestamp,
        ..Message::command_input(line)
    });
}

/// The settled command's verbatim outcome text, as command output.
fn handle_command_done(data: &Value, state: &mut ParseState, timestamp: Option<String>) {
    if data.get("kind").and_then(Value::as_str).is_none() {
        log::warn!("skipping DSH command/done without an outcome kind");
        state.note_warning();
        return;
    }
    let Some(text) = data
        .get("text")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
    else {
        return;
    };
    state.content_parts.push(text.to_string());
    state.messages.push(Message {
        timestamp,
        ..Message::command_output(text)
    });
}

/// A model request retry: `[retry] retry <n>/<max> after <ms> ms (<code>)`
/// plus the failure message (`always` mode has no retry ceiling, so no
/// `/<max>`).
fn handle_llm_retry(data: &Value, state: &mut ParseState, timestamp: Option<String>) {
    let (Some(retry), Some(delay_ms)) = (
        data.get("retry").and_then(Value::as_u64),
        data.get("delayMs").and_then(Value::as_f64),
    ) else {
        log::warn!("skipping DSH llm/retry without retry details");
        state.note_warning();
        return;
    };
    let attempt = match data.get("maxRetries").and_then(Value::as_u64) {
        Some(max) => format!("{retry}/{max}"),
        None => retry.to_string(),
    };
    let mut summary = format!("retry {attempt} after {} ms", delay_ms.round());
    if let Some(code) = data.pointer("/failure/code").and_then(Value::as_str) {
        summary.push_str(&format!(" ({code})"));
    }
    let content = match data
        .pointer("/failure/message")
        .and_then(Value::as_str)
        .filter(|message| !message.trim().is_empty())
    {
        Some(message) => format!("[retry] {summary}\n{message}"),
        None => format!("[retry] {summary}"),
    };
    state.messages.push(Message {
        timestamp,
        ..Message::system(content)
    });
}

/// A turn that ended other than `completed` surfaces as a tagged status line.
fn handle_turn_end(data: &Value, state: &mut ParseState, timestamp: Option<String>) {
    let reason = data.get("reason").unwrap_or(&MISSING);
    let Some(kind) = reason.get("kind").and_then(Value::as_str) else {
        log::warn!("skipping DSH turn/end without a reason kind");
        state.note_warning();
        return;
    };
    let content = match kind {
        // A fork seed's closer marks the copy boundary, not an outcome.
        "completed" | "forked" => return,
        "error" => {
            let message = reason
                .pointer("/error/message")
                .and_then(Value::as_str)
                .filter(|message| !message.trim().is_empty());
            message.map_or_else(
                || "[turn_failed]".to_string(),
                |message| format!("[turn_failed]\n{message}"),
            )
        }
        "aborted" => match reason.pointer("/reason/kind").and_then(Value::as_str) {
            Some("hook") => {
                let detail = reason
                    .pointer("/reason/reason")
                    .and_then(Value::as_str)
                    .unwrap_or("hook");
                format!("[turn_cancelled] hook: {detail}")
            }
            Some(cause @ ("parent" | "disposed")) => format!("[turn_cancelled] {cause}"),
            _ => "[turn_cancelled]".to_string(),
        },
        "interrupted" => "[turn_interrupted]".to_string(),
        "blocked" => "[turn_blocked]".to_string(),
        "max-tokens" => "[turn_max_tokens]".to_string(),
        other => format!("[turn_ended] {other}"),
    };
    state.messages.push(Message {
        timestamp,
        ..Message::system(content)
    });
}

fn handle_chunk_event(
    event_type: &str,
    data: &Value,
    state: &mut ParseState,
    timestamp: Option<String>,
) {
    let (Some(turn), Some(step)) = (
        data.get("turn").and_then(Value::as_u64),
        data.get("step").and_then(Value::as_u64),
    ) else {
        return;
    };
    let key = (turn as u32, step as u32);
    if state.assembled_steps.contains(&key) {
        // The step's assistant/message already assembled; its chunks were
        // superseded, so an out-of-order chunk row must not re-buffer text.
        return;
    }
    let buf = state.chunk_bufs.entry(key).or_default();
    match event_type {
        "assistant/chunk" => {
            let Some(chunk) = data.get("chunk") else {
                return;
            };
            // Usage chunks carry no block index — capture them before the
            // index gate, so an interrupted step keeps its token accounting.
            if chunk.get("type").and_then(Value::as_str) == Some("usage") {
                if let Some(usage) = chunk
                    .get("usage")
                    .and_then(|usage| token_usage_from(usage, &DSH_USAGE_KEYS))
                {
                    buf.usage = Some(usage);
                    if timestamp.is_some() {
                        buf.usage_timestamp = timestamp;
                    }
                }
                return;
            }
            let Some(index) = chunk.get("index").and_then(Value::as_u64) else {
                return;
            };
            let index = index as usize;
            match chunk.get("type").and_then(Value::as_str).unwrap_or("") {
                "text-delta" => {
                    if let Some(text) = chunk.get("text").and_then(Value::as_str) {
                        buf.text.entry(index).or_default().push_str(text);
                    }
                }
                "reasoning-delta" => {
                    if let Some(text) = chunk.get("text").and_then(Value::as_str) {
                        buf.reasoning.entry(index).or_default().push_str(text);
                    }
                }
                "tool-call-delta" => {
                    let id = chunk
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let name = chunk
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let arguments_delta = chunk
                        .get("argumentsDelta")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let entry = buf
                        .tool_calls
                        .entry(index)
                        .or_insert_with(|| (id.clone(), name.clone(), String::new()));
                    entry.0 = id;
                    if name.is_some() {
                        entry.1 = name;
                    }
                    entry.2.push_str(arguments_delta);
                }
                _ => {}
            }
        }
        "text-chunks" | "reasoning-chunks" => {
            let Some(index) = data.get("index").and_then(Value::as_u64) else {
                return;
            };
            let joined: String = data
                .get("texts")
                .and_then(Value::as_array)
                .map(|texts| texts.iter().filter_map(Value::as_str).collect::<String>())
                .unwrap_or_default();
            if joined.is_empty() {
                return;
            }
            let index = index as usize;
            let target = if event_type == "text-chunks" {
                &mut buf.text
            } else {
                &mut buf.reasoning
            };
            target.entry(index).or_default().push_str(&joined);
        }
        "tool-call-chunks" => {
            let Some(index) = data.get("index").and_then(Value::as_u64) else {
                return;
            };
            let id = data
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let name = data.get("name").and_then(Value::as_str).map(str::to_string);
            let args: String = data
                .get("args")
                .and_then(Value::as_array)
                .map(|args| args.iter().filter_map(Value::as_str).collect::<String>())
                .unwrap_or_default();
            let index = index as usize;
            let entry = buf
                .tool_calls
                .entry(index)
                .or_insert_with(|| (id.clone(), name.clone(), String::new()));
            entry.0 = id;
            if name.is_some() {
                entry.1 = name;
            }
            entry.2.push_str(&args);
        }
        _ => {}
    }
}

/// Flush a step's buffered chunk deltas as transcript messages. Only called
/// for steps whose `assistant/message` never assembled (interrupted stream);
/// the normal path removes the buffer when the message arrives.
fn flush_step_chunks(state: &mut ParseState, turn: u32, step: u32) {
    let Some(buf) = state.chunk_bufs.remove(&(turn, step)) else {
        return;
    };
    let produced_start = state.messages.len();
    let mut indices: Vec<usize> = buf
        .text
        .keys()
        .chain(buf.reasoning.keys())
        .chain(buf.tool_calls.keys())
        .copied()
        .collect();
    indices.sort_unstable();
    indices.dedup();
    for index in indices {
        if let Some(text) = buf
            .reasoning
            .get(&index)
            .filter(|text| !text.trim().is_empty())
        {
            state
                .messages
                .push(Message::system(format!("[thinking]\n{text}")));
        }
        if let Some(text) = buf.text.get(&index).filter(|text| !text.trim().is_empty()) {
            state.content_parts.push(text.clone());
            state.messages.push(Message::assistant(text.clone()));
        }
        if let Some((call_id, name, arguments)) = buf.tool_calls.get(&index)
            && !state.tool_by_call_id.contains_key(call_id)
        {
            let name = name.as_deref().unwrap_or("tool");
            push_tool_message(state, name, arguments, Some(call_id), None);
        }
    }
    // Mirror the assembled-message path: the step's streamed usage lands in
    // `usage_events` and on the flush's last non-System message, so an
    // interrupted step still counts toward the session's tokens.
    if let Some(usage) = buf.usage {
        state.push_usage_event(&usage, None, buf.usage_timestamp.as_deref());
        if let Some(last) = state.messages[produced_start..]
            .iter_mut()
            .filter(|message| message.role != MessageRole::System)
            .last()
        {
            last.token_usage = Some(usage);
        } else {
            state.messages.push(Message {
                token_usage: Some(usage),
                ..Message::assistant(String::new())
            });
        }
    }
}

/// `$DSH_HOME/attachments/v1/objects` for a log at
/// `$DSH_HOME/sessions/<project-key>/<session-id>/<artifact>`; `None` for a
/// log outside that layout.
fn attachment_objects_dir(path: &Path) -> Option<PathBuf> {
    let sessions = path.ancestors().nth(3)?;
    if sessions.file_name()? != "sessions" {
        return None;
    }
    Some(
        sessions
            .parent()?
            .join("attachments")
            .join("v1")
            .join("objects"),
    )
}

/// Parse one DSH session artifact into a [`ParsedSession`]. Returns `None`
/// for files that cannot be opened/decompressed, lack a session header, or
/// contain no surfaced messages (a session that never started).
pub fn parse_session_file(path: &Path) -> Option<ParsedSession> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) => {
            log::warn!("failed to open DSH session '{}': {error}", path.display());
            return None;
        }
    };
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => {
            log::warn!(
                "failed to read DSH session metadata '{}': {error}",
                path.display()
            );
            return None;
        }
    };
    let file_size = metadata.len();
    let source_mtime = metadata
        .modified()
        .ok()
        .and_then(system_time_to_epoch_seconds)
        .unwrap_or(0);
    let reader = match open_log_reader(path, file) {
        Ok(reader) => reader,
        Err(error) => {
            log::warn!("failed to open DSH session '{}': {error}", path.display());
            return None;
        }
    };
    let mut state = ParseState {
        attachment_objects: attachment_objects_dir(path),
        ..ParseState::default()
    };
    let header = scan_records(reader, path, &mut state)?;
    if state.seed_cut.take().is_some() {
        // The log ends inside its inherited prefix: nothing is local yet.
        state.drop_inherited_usage();
    }
    // Torn logs may lack the closing step/end; flush whatever is left.
    let mut pending_steps: Vec<(u32, u32)> = state.chunk_bufs.keys().copied().collect();
    // Deterministic order: flush in (turn, step) sequence, not HashMap order.
    pending_steps.sort_unstable();
    for (turn, step) in pending_steps {
        flush_step_chunks(&mut state, turn, step);
    }
    if state.messages.is_empty() {
        log::debug!(
            "skipping DSH session '{}': no surfaced messages",
            path.display()
        );
        return None;
    }
    let content_text = state.content_parts.join("\n");
    let meta = assemble_session_meta(path, &header, &state, file_size, source_mtime);
    Some(ParsedSession {
        meta,
        messages: state.messages,
        content_text,
        parse_warning_count: state.parse_warning_count,
        child_session_ids: Vec::new(),
        usage_events: state.usage_events,
        source_mtime,
    })
}

fn assemble_session_meta(
    path: &Path,
    header: &DshHeader,
    state: &ParseState,
    file_size: u64,
    source_mtime: i64,
) -> SessionMeta {
    let id = header.id.clone().unwrap_or_else(|| {
        path.parent()
            .and_then(|parent| parent.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default()
    });
    let project_path = header.cwd.clone().unwrap_or_default();
    let project_name = Path::new(&project_path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let created_at = header.created_at.unwrap_or(0) / 1000;
    let updated_at = state
        .last_event_time_ms
        .map(|time| time / 1000)
        .unwrap_or(source_mtime);
    let parent_id = header.parent_session.clone().filter(|id| !id.is_empty());
    // `parentSession` alone is seed lineage — a forked/resumed branch carries
    // it too. Only `origin: "subagent"` marks a delegated child.
    let is_sidechain = header.origin.as_deref() == Some("subagent");
    // A delegated session is never auto-titled, so the parent-chosen
    // delegation label wins when present. DSH's `fallback` title is only the
    // prompt's leading words — sibling workflow agents share it — so the full
    // first prompt outranks it. `first_user_text` is set by `push_user` for
    // every surfaced direct prompt, so it is exactly the first User message's
    // text; no scan needed.
    let title = if is_sidechain {
        state.descriptor_label.clone()
    } else {
        None
    }
    .or_else(|| state.latest_title.clone())
    .or_else(|| {
        state
            .first_user_text
            .as_deref()
            .map(|text| session_title(Some(text)))
    })
    .or_else(|| state.fallback_title.clone())
    .unwrap_or_else(|| session_title(None));
    SessionMeta {
        id,
        provider: Provider::Dsh,
        title,
        project_path,
        project_name,
        created_at,
        updated_at,
        message_count: state.messages.len() as u32,
        file_size_bytes: file_size,
        source_path: path.to_string_lossy().to_string(),
        is_sidechain,
        variant_name: state
            .agent_preset
            .clone()
            .or_else(|| header.agent_preset.clone()),
        model: state.model.clone(),
        cc_version: None,
        git_branch: None,
        parent_id,
        input_tokens: 0,
        output_tokens: 0,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
    }
}
