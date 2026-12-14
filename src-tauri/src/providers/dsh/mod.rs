pub mod parser;
const COMPRESSED_LOG_NAME: &str = "session.jsonl.zstd";
const PLAIN_LOG_NAME: &str = "session.jsonl";

/// Rank a session artifact by `(format version, compressed)`: newer DSH
/// releases persist versioned artifacts (`session.v2.jsonl.zstd`,
/// `session.v3.jsonl.zstd`, …) alongside — or in place of — the unversioned
/// names, and a directory mid-migration can hold several generations at
/// once (highest version wins; the compressed encoding wins ties, mirroring
/// the old plain-vs-zstd rule). Returns `None` for non-artifacts
/// (`session.lock`, `*.Zone.Identifier`, …).
pub(crate) fn artifact_rank(file_name: &str) -> Option<(u64, bool)> {
    if file_name == PLAIN_LOG_NAME {
        return Some((0, false));
    }
    if file_name == COMPRESSED_LOG_NAME {
        return Some((0, true));
    }
    let rest = file_name.strip_prefix("session.v")?;
    let dot = rest.find('.')?;
    let version: u64 = rest[..dot].parse().ok()?;
    match &rest[dot..] {
        ".jsonl" => Some((version, false)),
        ".jsonl.zstd" => Some((version, true)),
        _ => None,
    }
}
