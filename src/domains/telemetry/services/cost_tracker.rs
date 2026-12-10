//! Aggregate authoritative Hermes usage counts by session without inventing prices.
use std::collections::BTreeMap;

use crate::domains::telemetry::core::cost::{report_line, session_total, usage_record};
use crate::domains::telemetry::repositories::{append_total, append_usage, cost_rows, prices};
use crate::domains::telemetry::schemes::{ApiUsage, CostRow, SessionTotal};
use crate::shared::schemes::HookPayload;
use crate::shared::state::StateStore;

/// Print the latest per-session totals without exposing prompts or other content.
pub fn report() {
    let Ok(store) = StateStore::from_env() else {
        println!("No session cost records yet.");
        return;
    };
    let mut totals: BTreeMap<String, SessionTotal> = BTreeMap::new();
    for row in cost_rows(&store) {
        if let CostRow::SessionTotal(total) = row {
            if let Some(session) = total.session_id.clone() {
                totals.insert(session, total);
            }
        }
    }
    if totals.is_empty() {
        println!("No session cost records yet.");
        return;
    }
    println!("Session\tModel\tInput tokens\tOutput tokens\tEstimated cost (USD)");
    for (session, row) in totals {
        println!("{}", report_line(&session, &row));
    }
}

fn session_usage<'a>(rows: &'a [CostRow], session: &'a str) -> impl Iterator<Item = &'a ApiUsage> {
    rows.iter().filter_map(move |row| match row {
        CostRow::ApiUsage(u) if u.session_id.as_deref() == Some(session) => Some(u),
        _ => None,
    })
}

pub fn run(payload: &HookPayload) {
    let Ok(store) = StateStore::from_env() else {
        return;
    };
    let session = payload.session();
    match payload.event_name() {
        "post_api_request" => {
            if session.is_empty() {
                return;
            }
            let row = usage_record(payload);
            if let Some(id) = row.api_request_id.as_ref() {
                let rows = cost_rows(&store);
                if session_usage(&rows, session).any(|r| r.api_request_id.as_ref() == Some(id)) {
                    return;
                }
            }
            append_usage(&store, row);
        }
        "post_llm_call" => {
            if session.is_empty() {
                return;
            }
            let rows = cost_rows(&store);
            let usage: Vec<&ApiUsage> = session_usage(&rows, session).collect();
            append_total(&store, session_total(session, &usage, &prices(&store)));
        }
        _ => {}
    }
}
