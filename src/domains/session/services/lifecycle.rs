use crate::domains::session::core::{skill_id, skill_outcome, skill_version};
use crate::domains::session::repositories::append_skill_run;
use crate::domains::session::schemes::SkillRun;
use crate::shared::schemes::HookPayload;

pub fn lifecycle(payload: &HookPayload) {
    if std::env::var("FOUNDATION_SKILL_TRACK").ok().as_deref() != Some("1") {
        return;
    }
    if payload.non_object.is_some()
        || payload.hook_event_name.as_deref() != Some("post_tool_call")
        || !payload
            .tool_name
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case("skill"))
    {
        return;
    }
    let Some(input) = payload.tool_input.as_ref() else {
        return;
    };
    let Some(id) = skill_id(input) else {
        return;
    };
    let outcome = skill_outcome(
        payload.status.as_deref().unwrap_or(""),
        payload.result.as_ref(),
        payload.error_message_present,
    );
    append_skill_run(&SkillRun {
        outcome,
        skill_id: id,
        skill_version: skill_version(input),
        task_description: format!("Skill invocation: {id}"),
    });
}
