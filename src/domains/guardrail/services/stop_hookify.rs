use regex::Regex;
use std::path::Path;

use crate::domains::guardrail::repositories::load_rules;
use crate::shared::schemes::{proceed, HookPayload};
use crate::shared::stdout::emit;

pub fn run(payload: &HookPayload) {
    let cwd = payload.cwd.as_deref().unwrap_or("");
    let response = payload.final_response.as_deref().unwrap_or("");
    if cwd.is_empty() || response.is_empty() {
        return;
    }
    for loaded in load_rules(Path::new(cwd)) {
        let rule = &loaded.rule;
        if rule.event() != Some("stop")
            || rule.action.as_deref() != Some("block")
            || rule.is_disabled()
        {
            continue;
        }
        let Some(pattern) = rule
            .pattern
            .as_deref()
            .filter(|s| !s.is_empty() && s.len() <= 256 && !s.contains("\\1"))
        else {
            continue;
        };
        let Ok(re) = Regex::new(&format!("(?i){pattern}")) else {
            continue;
        };
        if re.is_match(response) {
            let name = rule.name.as_deref().unwrap_or("stop rule");
            let message = if loaded.body.is_empty() {
                "Completion rule matched."
            } else {
                &loaded.body
            };
            emit(&proceed(format!("Hookify rule {name}: {message}")));
            return;
        }
    }
}
