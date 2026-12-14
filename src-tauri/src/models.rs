use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Claude,
    Codex,
    Antigravity,
    #[serde(rename = "opencode")]
    OpenCode,
    Kimi,
    Cursor,
    #[serde(rename = "cc-mirror")]
    CcMirror,
    Pi,
    Grok,
    Dsh,
    #[serde(rename = "mcode")]
    Mcode,
    Copilot,
    #[serde(rename = "commandcode")]
    CommandCode,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TokenTotals {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
}

impl std::fmt::Display for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMeta {
    pub id: String,
    pub provider: Provider,
    pub title: String,
    pub project_path: String,
    pub project_name: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub message_count: u32,
    pub file_size_bytes: u64,
    pub source_path: String,
    pub is_sidechain: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
    Tool,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    CommandInput,
    CommandOutput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub cache_creation_input_tokens: u32,
    pub cache_read_input_tokens: u32,
}

impl TokenUsage {
    pub fn total_tokens(&self) -> u64 {
        u64::from(self.input_tokens)
            + u64::from(self.output_tokens)
            + u64::from(self.cache_creation_input_tokens)
            + u64::from(self.cache_read_input_tokens)
    }
}

impl TokenTotals {
    pub fn add_usage(&mut self, usage: &TokenUsage) {
        self.input_tokens += u64::from(usage.input_tokens);
        self.output_tokens += u64::from(usage.output_tokens);
        self.cache_read_tokens += u64::from(usage.cache_read_input_tokens);
        self.cache_write_tokens += u64::from(usage.cache_creation_input_tokens);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpToolMetadata {
    pub server: String,
    pub tool: String,
    pub display: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ToolResultMode {
    #[default]
    Output,
    Raw,
    Terminal,
    Diff,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToolPresentation {
    pub icon: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_detail: Option<ToolDetail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_detail: Option<ToolDetail>,
    #[serde(default)]
    pub result_mode: ToolResultMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToolDetail {
    pub lines: Vec<ToolLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<ToolInlineDiff>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patch_diff: Option<Vec<ToolDiffLine>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub persisted_output_path: Option<String>,
    /// Image sources extracted from the structured result's content-part
    /// envelope (local paths, URLs, or data: URIs). The frontend renders
    /// these; it never digs into `structured` itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolLine {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolInlineDiff {
    pub old: String,
    pub new: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ToolDiffLineType {
    Context,
    Add,
    Remove,
    Skip,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToolDiffLine {
    #[serde(rename = "type")]
    pub kind: ToolDiffLineType,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolMetadata {
    pub raw_name: String,
    pub canonical_name: String,
    pub display_name: String,
    pub category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ids: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp: Option<McpToolMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_kind: Option<String>,
    /// True when the merged result body is an uninterpreted payload (unknown
    /// wire shape kept verbatim) rather than rendered output. Providers report
    /// this via `ToolResultFacts::raw_output`; presentation derives
    /// `ToolResultMode::Raw` from it and never from provider-side writes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub result_raw: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structured: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presentation: Option<ToolPresentation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: MessageRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_kind: Option<MessageKind>,
    pub content: String,
    pub timestamp: Option<String>,
    pub tool_name: Option<String>,
    pub tool_input: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_metadata: Option<ToolMetadata>,
    pub token_usage: Option<TokenUsage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// `messageId:requestId` hash for cross-file usage deduplication.
    ///
    /// `None` means the source provider does not expose a stable `(messageId, requestId)`
    /// pair — this is the norm for Codex / Antigravity / Kimi, where
    /// sessions are not split across files and usage rows cannot collide. Only Claude and
    /// OpenCode populate `Some(..)`. `None` here is *not* the CLAUDE.md "placeholder when a
    /// real value should be computed" antipattern — it is an explicit "unsupported" marker
    /// and `indexer.rs::compute_token_stats` simply skips dedup for those rows.
    #[serde(skip, default)]
    pub usage_hash: Option<String>,
}

impl Message {
    /// Construct a message with the given role and content; all optional
    /// fields default to `None`. Use the struct-update syntax
    /// (`Message { timestamp: Some(t), ..Message::assistant(content) }`)
    /// to override individual fields.
    pub fn new(role: MessageRole, content: impl Into<String>) -> Self {
        Self {
            role,
            message_kind: None,
            content: content.into(),
            timestamp: None,
            tool_name: None,
            tool_input: None,
            tool_metadata: None,
            token_usage: None,
            model: None,
            usage_hash: None,
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::new(MessageRole::User, content)
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new(MessageRole::Assistant, content)
    }

    pub fn system(content: impl Into<String>) -> Self {
        Self::new(MessageRole::System, content)
    }

    pub fn command_input(content: impl Into<String>) -> Self {
        Self {
            message_kind: Some(MessageKind::CommandInput),
            ..Self::user(content)
        }
    }

    pub fn command_output(content: impl Into<String>) -> Self {
        Self {
            message_kind: Some(MessageKind::CommandOutput),
            ..Self::assistant(content)
        }
    }
}

pub fn token_totals_from_messages(messages: &[Message]) -> TokenTotals {
    let mut totals = TokenTotals::default();
    for message in dedup_usage_messages(messages) {
        if !message_counts_for_usage(message) {
            continue;
        }
        if let Some(usage) = &message.token_usage {
            totals.add_usage(usage);
        }
    }
    totals
}

/// Collapse usage-bearing messages that share a `usage_hash`, keeping the
/// entry with the largest token total per hash.
///
/// Claude Code streams cumulative usage: one API call's usage appears on
/// several JSONL lines (same `messageId:requestId`), each carrying the
/// running total, so the largest entry is the call's final total. Keeping
/// the first entry instead would undercount output tokens. Messages
/// without a hash are kept as-is.
pub fn dedup_usage_messages(messages: &[Message]) -> Vec<&Message> {
    let mut best_index: HashMap<&str, usize> = HashMap::new();
    let mut deduped: Vec<&Message> = Vec::new();
    for message in messages {
        let Some(usage) = &message.token_usage else {
            continue;
        };
        let Some(hash) = message.usage_hash.as_deref() else {
            deduped.push(message);
            continue;
        };
        match best_index.get(hash) {
            Some(&index) => {
                let kept_total = deduped[index]
                    .token_usage
                    .as_ref()
                    .map_or(0, TokenUsage::total_tokens);
                if usage.total_tokens() > kept_total {
                    deduped[index] = message;
                }
            }
            None => {
                best_index.insert(hash, deduped.len());
                deduped.push(message);
            }
        }
    }
    deduped
}

fn message_counts_for_usage(message: &Message) -> bool {
    if message.token_usage.is_none() {
        return false;
    }
    if message.timestamp.as_deref().is_none_or(str::is_empty) {
        return false;
    }
    matches!(
        message.model.as_deref(),
        Some(model) if !model.is_empty() && model != "<synthetic>"
    )
}
