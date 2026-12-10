use crate::domains::session::core::previous_session_notice as notice;
use crate::domains::session::repositories::read_markers;
use crate::shared::schemes::HookPayload;

pub fn previous_session_notice(payload: &HookPayload) -> Option<&'static str> {
    let current = payload.session();
    if current.is_empty() {
        return None;
    }
    notice(&read_markers()?, current)
}
