use std::time::{SystemTime, UNIX_EPOCH};

use crate::domains::telemetry::core::mcp::{is_failure, is_unhealthy, server};
use crate::domains::telemetry::repositories::{append_mcp_failure, mcp_failures};
use crate::domains::telemetry::schemes::McpFailure;
use crate::shared::schemes::{block, HookPayload};
use crate::shared::state::StateStore;
use crate::shared::stdout::emit;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn run(payload: &HookPayload) {
    let Some(server) = payload.tool_name.as_deref().and_then(server) else {
        return;
    };
    let Ok(store) = StateStore::from_env() else {
        return;
    };
    match payload.event_name() {
        "post_tool_call" => {
            if is_failure(
                payload.status.as_deref().unwrap_or(""),
                payload.error_type_present,
                payload.error_message_present,
            ) {
                append_mcp_failure(
                    &store,
                    &McpFailure {
                        failed_at_ms: Some(now_ms()),
                        server: Some(server),
                    },
                );
            }
        }
        "pre_tool_call" => {
            let last_failure = mcp_failures(&store)
                .into_iter()
                .rev()
                .find(|r| r.server.as_deref() == Some(server.as_str()))
                .and_then(|r| r.failed_at_ms);
            if is_unhealthy(now_ms(), last_failure) {
                emit(&block(format!("MCP server {server} recently failed; retry after the health-check TTL. Hermes exposes no reconnect API to this hook.")));
            }
        }
        _ => {}
    }
}
