use std::path::Path;

use crate::domains::session::core::detect_package_manager;
use crate::domains::session::repositories::{append_marker, has_file};
use crate::domains::session::schemes::MarkerRecord;
use crate::shared::schemes::HookPayload;

/// Hermes `on_session_start`/`on_session_finalize` side effects that do not
/// depend on Claude Code's hook-stdout protocol.
pub fn run(payload: &HookPayload) {
    match payload.hook_event_name.as_deref() {
        Some("on_session_start") => {
            session_start(payload);
            marker(payload, "session:start:marker");
        }
        Some("on_session_end") => marker(payload, "session:turn:end"),
        Some("on_session_finalize") => marker(payload, "session:end:marker"),
        _ => {}
    }
}

fn session_start(payload: &HookPayload) {
    let cwd = payload
        .cwd
        .as_deref()
        .map(Path::new)
        .unwrap_or(Path::new("."));
    if let Some((manager, lockfile)) = detect_package_manager(|file| has_file(cwd, file)) {
        eprintln!(
            "[foundation/session-start] package manager detected: {}",
            serde_json::json!({"manager": manager, "lockfile": lockfile})
        );
    }
    // Hermes builds the system prompt before `on_session_start` and ignores
    // observer return values. ECC's restored-context injection therefore has
    // no equivalent at this boundary; this callback intentionally only reports
    // detection and does not pretend to inject context.
}

fn marker(payload: &HookPayload, event: &str) {
    append_marker(&MarkerRecord {
        completed: payload.completed,
        event,
        interrupted: payload.interrupted,
        platform: payload.platform.as_deref(),
        reason: payload.reason.as_deref(),
        session_id: payload.session(),
        turn_exit_reason: payload.turn_exit_reason.as_deref(),
    });
}
