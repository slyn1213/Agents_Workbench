use crate::models::{McpToolMetadata, Provider};

pub fn parse_mcp_tool_name(name: &str) -> Option<McpToolMetadata> {
    super::registry::parse_mcp_tool_name(name)
}

pub fn canonical_tool_name(provider: Provider, name: &str) -> String {
    super::registry::canonical_name(provider, name)
}

pub(super) fn tool_category(canonical_name: &str, raw_name: &str) -> String {
    super::registry::category_for(canonical_name, raw_name)
}

pub(super) fn display_tool_name(raw_name: &str, canonical_name: &str) -> String {
    super::registry::display_name(raw_name, canonical_name)
}
