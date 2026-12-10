//! Persist privacy-minimal per-turn metadata for cross-session state.
use crate::domains::session::core::session_summary;
use crate::domains::session::schemes::SummaryRecord;
use crate::shared::schemes::HookPayload;
use crate::shared::state::{validate_session_id, StateStore};

pub fn run(payload: &HookPayload) {
    if payload.hook_event_name.as_deref() != Some("post_llm_call") {
        return;
    }
    let session_id = match payload.session_id.as_deref() {
        Some(id) if validate_session_id(id).is_ok() => id,
        _ => return,
    };
    let Some(history) = payload.history() else {
        return;
    };
    let record = SummaryRecord::new(
        "stop:session-end",
        session_id,
        Some(session_summary::build(&history)),
    );
    if let Ok(store) = StateStore::from_env() {
        if store.is_opted_in("session-summary", false).unwrap_or(false) {
            let _ = store.append("session-summary", &record);
        }
    }
}
