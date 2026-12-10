use crate::shared::schemes::HookPayload;

pub fn run(payload: &HookPayload) {
    if payload.hook_event_name.as_deref() != Some("post_tool_call") {
        return;
    }

    crate::domains::telemetry::services::observe::run(payload);
    super::lifecycle::lifecycle(payload);
}
