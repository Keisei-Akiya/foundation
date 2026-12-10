use crate::domains::guardrail::core::{doc_path, is_ad_hoc_doc};
use crate::shared::pending_context::{drain, queue};
use crate::shared::schemes::{ContextReply, HookPayload};
use crate::shared::state::StateStore;
use crate::shared::stdout::emit;

pub fn run(payload: &HookPayload) {
    let Ok(store) = StateStore::from_env() else {
        return;
    };
    let session = payload.session();
    match payload.event_name() {
        "pre_tool_call" => {
            if payload.tool_name.as_deref() != Some("write_file") {
                return;
            }
            let path = payload
                .tool_input
                .as_ref()
                .and_then(doc_path)
                .filter(|path| is_ad_hoc_doc(path));
            if let Some(path) = path {
                queue(&store, session, &format!("[Hook] WARNING: Ad-hoc documentation filename detected. File: {path}. Consider using a structured path (docs/, .claude/, skills/, .github/, benchmarks/, templates/)."));
            }
        }
        "pre_llm_call" => {
            if let Some(context) = drain(&store, session) {
                emit(&ContextReply { context });
            }
        }
        _ => {}
    }
}
