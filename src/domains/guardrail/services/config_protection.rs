use crate::domains::guardrail::core::{
    base_name, config_candidates, is_protected_name, warn, EDIT_TOOLS,
};
use crate::shared::schemes::{DecisionReply, HookPayload};
use crate::shared::stdout::emit;

pub fn run_config_protection(payload: &HookPayload) {
    if let Some(kind) = payload.non_object {
        warn(&format!("payload is {kind}, not an object — allowing"));
        return;
    }
    let tool = payload.tool_name.as_deref().unwrap_or("");
    if !EDIT_TOOLS.contains(&tool) {
        return;
    }
    let Some(input) = payload.tool_input.as_ref() else {
        warn("tool_input is not an object — allowing");
        return;
    };
    let candidates = config_candidates(input);
    if candidates.is_empty() {
        warn(&format!(
            "no path found in tool_input for tool {tool:?} — allowing"
        ));
        return;
    }
    for candidate in candidates {
        if is_protected_name(&candidate) && std::fs::symlink_metadata(&candidate).is_ok() {
            let base = base_name(&candidate);
            emit(&DecisionReply {
                decision: "block",
                reason: format!("BLOCKED: modifying {base} is not allowed. Fix the source code so the linter/formatter passes instead of weakening the config. For a legitimate config change, ask the owner to edit it directly."),
            });
            return;
        }
    }
}
