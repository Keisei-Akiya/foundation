use crate::domains::guardrail::core::worktrunk::{evaluate, input_failure, Decision};
use crate::shared::schemes::{block, HookPayload, Profile};
use crate::shared::stdout::emit;

/// 既定プロファイルの terminal 呼び出しだけを対象にする。
fn decide(payload: &HookPayload) -> Decision {
    let other_profile = match &payload.profile {
        Some(Profile::Name(name)) => name != "default",
        Some(Profile::Other(_)) => true,
        None => false,
    };
    if other_profile || payload.tool_name.as_deref() != Some("terminal") {
        return Decision::Allow;
    }
    match payload.input().and_then(|input| input.command.as_deref()) {
        Some(command) => evaluate(command),
        None => input_failure(),
    }
}

/// Prints the policy decision using the hook's stable JSON protocol.
pub fn run(payload: &HookPayload) {
    match decide(payload) {
        Decision::Allow => println!("{{}}"),
        Decision::Block(message) => emit(&block(message)),
    }
}
