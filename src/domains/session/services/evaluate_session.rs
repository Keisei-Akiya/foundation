//! Mark sessions eligible for pattern review without auto-generating skills.
use crate::domains::session::core::MIN_SESSION_LENGTH;
use crate::domains::session::schemes::EvaluationRecord;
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
    let user_message_count = history
        .iter()
        .filter(|m| m.kind.as_deref() == Some("user") || m.role.as_deref() == Some("user"))
        .count();
    if user_message_count < MIN_SESSION_LENGTH {
        return;
    }
    let record = EvaluationRecord {
        event: "stop:evaluate-session",
        minimum_messages: MIN_SESSION_LENGTH,
        session_id,
        status: "eligible_for_manual_review",
        user_message_count,
    };
    if let Ok(store) = StateStore::from_env() {
        if store
            .is_opted_in("session-evaluation", true)
            .unwrap_or(false)
        {
            let _ = store.append("session-evaluation", &record);
        }
    }
}
