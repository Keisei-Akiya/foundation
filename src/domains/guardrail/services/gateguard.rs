use std::path::Path;

use crate::domains::guardrail::core::{
    gateguard_paths, is_gateguard_write_tool, is_sensitive_path,
};
use crate::domains::guardrail::repositories::{gateguard_mark, gateguard_seen, is_hard_linked};
use crate::domains::guardrail::schemes::GateguardRecord;
use crate::shared::schemes::{block, HookPayload};
use crate::shared::state::StateStore;
use crate::shared::stdout::emit;

pub fn run(payload: &HookPayload) {
    if payload.event_name() != "pre_tool_call" {
        return;
    }
    let Some(tool) = payload.tool_name.as_deref() else {
        return;
    };
    if !is_gateguard_write_tool(tool) {
        return;
    }
    let Some(input) = payload.input() else {
        return;
    };
    let files = gateguard_paths(input);
    if files.is_empty() {
        return;
    }
    let session = payload
        .session_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown");
    let Ok(store) = StateStore::from_env() else {
        return;
    };
    for file in files {
        let key = format!("{}:{}", session, file);
        if gateguard_seen(&store, &key) {
            continue;
        }
        let record = GateguardRecord {
            hard_link: is_hard_linked(Path::new(&file)),
            key,
            sensitive: is_sensitive_path(&file),
        };
        if gateguard_mark(&store, &record).is_err() {
            return;
        }
        emit(&block(format!("GateGuard first edit/write for {file}: state the relevant facts and verify the target before retrying. Sensitive and hard-linked files remain subject to this first-touch check.")));
        return;
    }
}
