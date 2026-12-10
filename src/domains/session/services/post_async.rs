//! Detached `post_tool_call` worker; only routes existing opt-in equivalents.
use crate::shared::schemes::HookPayload;

pub fn run(payload: &HookPayload) {
    if payload.hook_event_name.as_deref() != Some("post_tool_call") {
        return;
    }

    // ECC's asynchronous observer and skill tracker have native counterparts.
    // The observer applies its own opt-in config gate; lifecycle applies its
    // FOUNDATION_SKILL_TRACK opt-in and skill/tool validation.
    crate::domains::telemetry::services::observe::run(payload);
    super::lifecycle::lifecycle(payload);

    // The upstream quality-gate and bash-dispatcher child hooks are not ported
    // in this binary yet; do not synthesize behavior or persist tool contents.
}
