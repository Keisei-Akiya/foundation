use crate::domains::session::core::compact_checkpoint;
use crate::domains::session::schemes::CountRecord;
use crate::shared::pending_context::queue;
use crate::shared::schemes::HookPayload;
use crate::shared::state::StateStore;

const COUNTS: &str = "suggest-compact-counts";

pub fn run(payload: &HookPayload) {
    let Ok(store) = StateStore::from_env() else {
        return;
    };
    if payload.hook_event_name.as_deref() != Some("pre_tool_call") {
        return;
    }
    let session = payload.session();
    if session.is_empty() {
        return;
    }
    let Ok(records) = store.read::<CountRecord>(COUNTS) else {
        return;
    };
    let count = records
        .iter()
        .filter(|r| r.session_id.as_deref() == Some(session))
        .count() as u64
        + 1;
    let record = CountRecord {
        session_id: Some(session.to_owned()),
    };
    if store.append(COUNTS, &record).is_err() {
        return;
    }
    if let Some(message) = compact_checkpoint(count) {
        queue(&store, session, &message);
    }
}
