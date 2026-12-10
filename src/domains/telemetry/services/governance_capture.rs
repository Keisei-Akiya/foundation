use crate::domains::telemetry::core::governance::{
    dangerous_patterns, is_shell_tool, matches_secret, sensitive_path, MAX_TEXT,
};
use crate::domains::telemetry::schemes::{GovernanceEvent, GovernancePayload};
use crate::shared::schemes::HookPayload;
use crate::shared::state::StateStore;

const PHASE: &str = "pre";

fn event<'a>(
    event_type: &'static str,
    payload: GovernancePayload<'a>,
    session: Option<&'a str>,
) -> GovernanceEvent<'a> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    GovernanceEvent {
        event_type,
        id: format!("gov-{now}"),
        payload,
        resolution: None,
        resolved_at: None,
        session_id: session,
    }
}

pub fn run(payload: &HookPayload) {
    if std::env::var("FOUNDATION_GOVERNANCE_CAPTURE")
        .ok()
        .as_deref()
        != Some("1")
    {
        return;
    }
    let Some(tool) = payload.tool_name.as_deref() else {
        return;
    };
    let text = &payload.tool_input_json;
    if text.len() > MAX_TEXT {
        return;
    }
    let session = payload.session_id.as_deref().filter(|s| !s.is_empty());
    let input = payload.tool_input.as_ref();
    let mut events = Vec::new();
    let secrets = matches_secret(text);
    if !secrets.is_empty() {
        events.push(event(
            "secret_detected",
            GovernancePayload::Secret {
                hook_phase: PHASE,
                location: "input",
                secret_types: secrets,
                severity: "critical",
                tool_name: tool,
            },
            session,
        ));
    }
    let path = input.and_then(|i| i.file_path.as_deref().or(i.path.as_deref()));
    if path.is_some_and(sensitive_path) {
        events.push(event(
            "policy_violation",
            GovernancePayload::Policy {
                hook_phase: PHASE,
                reason: "sensitive_file_access",
                severity: "warning",
                tool_name: tool,
            },
            session,
        ));
    }
    if is_shell_tool(tool) {
        if let Some(command) = input.and_then(|i| i.command.as_deref()) {
            let patterns = dangerous_patterns(command);
            if !patterns.is_empty() {
                events.push(event(
                    "approval_requested",
                    GovernancePayload::Approval {
                        hook_phase: PHASE,
                        matched_patterns: patterns,
                        severity: "high",
                        tool_name: tool,
                    },
                    session,
                ));
            }
        }
    }
    let Ok(store) = StateStore::from_env() else {
        return;
    };
    for event in &events {
        // Hermes captures and discards hook subprocess stderr. Persist the
        // already-sanitized event so opt-in governance output is inspectable.
        let _ = store.append("governance-capture", event);
    }
}
