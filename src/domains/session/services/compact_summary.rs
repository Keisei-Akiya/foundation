use std::path::Path;

use crate::domains::session::core::{last_record, session_summary};
use crate::domains::session::repositories::enabled_home;
use crate::domains::session::schemes::SummaryRecord;
use crate::shared::schemes::{ContextReply, HookPayload};
use crate::shared::state::{validate_session_id, StateStore};
use crate::shared::stdout::emit;

const STORE: &str = "compact-summary";

fn session_id(payload: &HookPayload) -> Option<&str> {
    let id = payload.session_id.as_deref()?;
    validate_session_id(id).ok()?;
    Some(id)
}

pub fn run(payload: &HookPayload) {
    let Some(home) = enabled_home(STORE) else {
        return;
    };
    let Some(id) = session_id(payload) else {
        return;
    };
    let Ok(store) = StateStore::new(Path::new(&home)) else {
        return;
    };
    let Ok(records) = store.read::<SummaryRecord>(STORE) else {
        return;
    };
    match payload.event_name_or_event() {
        "post_llm_call" => {
            let history = payload.history().unwrap_or_default();
            let summary = session_summary::build(&history);
            let _ = store.append(
                STORE,
                &SummaryRecord::new("summary_saved", id, Some(summary)),
            );
        }
        "post_compaction" => {
            if last_record(&records, id)
                .is_some_and(|r| r.is_event("summary_saved") || r.is_event("restored"))
            {
                let _ = store.append(STORE, &SummaryRecord::new("restore_pending", id, None));
            }
        }
        "pre_llm_call" => {
            if !last_record(&records, id).is_some_and(|r| r.is_event("restore_pending")) {
                return;
            }
            let Some(summary) = records.iter().rev().find_map(|record| {
                (record.session_id.as_deref() == Some(id) && record.is_event("summary_saved"))
                    .then_some(record.summary.as_deref())
                    .flatten()
            }) else {
                return;
            };
            let restored = SummaryRecord::new("restored", id, Some(summary.to_owned()));
            if store.append(STORE, &restored).is_ok() {
                emit(&ContextReply {
                    context: format!("Recent work summary after context compaction:\n{summary}"),
                });
            }
        }
        _ => {}
    }
}
