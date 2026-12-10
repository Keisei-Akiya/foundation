pub const TTL_MS: u64 = 120_000;

/// `mcp__<server>__<tool>` から MCP サーバー名を取り出す。
pub fn server(tool_name: &str) -> Option<String> {
    let rest = tool_name.strip_prefix("mcp__")?;
    let server = rest.split("__").next()?;
    if server.is_empty()
        || !server
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return None;
    }
    Some(server.to_owned())
}

pub fn is_failure(status: &str, error_type: bool, error_message: bool) -> bool {
    ["error", "failed", "failure", "timeout", "timed_out"]
        .contains(&status.to_ascii_lowercase().as_str())
        || error_type
        || error_message
}

pub fn is_unhealthy(now_ms: u64, failed_at_ms: Option<u64>) -> bool {
    failed_at_ms.is_some_and(|t| now_ms.saturating_sub(t) <= TTL_MS)
}
