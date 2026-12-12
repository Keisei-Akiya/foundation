use regex::Regex;
use std::path::Path;

use crate::domains::guardrail::core::load_rule;
use crate::domains::guardrail::repositories::load_rule_files;
use crate::shared::schemes::{DecisionReply, HookPayload, ToolInput};
use crate::shared::stdout::emit;

const BASH_TOOLS: &[&str] = &["terminal", "bash", "Bash"];
const FILE_TOOLS: &[&str] = &[
    "read_file",
    "write_file",
    "patch",
    "edit_file",
    "apply_patch",
    "Edit",
    "Write",
    "MultiEdit",
];

fn targets<'a>(event: &str, tool: &str, args: &'a ToolInput) -> Option<Vec<&'a str>> {
    if event == "bash" && BASH_TOOLS.contains(&tool) {
        return Some(vec![args.command.as_deref().unwrap_or("")]);
    }
    if event == "file" && FILE_TOOLS.contains(&tool) {
        return Some(
            [
                &args.path,
                &args.file_path,
                &args.old_string,
                &args.new_string,
                &args.content,
            ]
            .into_iter()
            .filter_map(|v| v.as_deref())
            .collect(),
        );
    }
    None
}

pub fn hookify(payload: &HookPayload) {
    let (Some(cwd), Some(tool), Some(args)) = (
        payload.cwd.as_deref(),
        payload.tool_name.as_deref(),
        payload.tool_input.as_ref(),
    ) else {
        return;
    };
    for loaded in load_rule_files(Path::new(cwd))
        .into_iter()
        .filter_map(load_rule)
    {
        let rule = &loaded.rule;
        if rule.is_disabled()
            || !["bash", "file"].contains(&rule.event().unwrap_or(""))
            || rule.action.as_deref().is_some_and(|v| v != "block")
        {
            continue;
        }
        let Some(pattern) = rule.pattern.as_deref() else {
            continue;
        };
        if pattern.is_empty()
            || pattern.len() > 256
            || pattern.contains("\\1")
            || pattern.contains("(? <")
        {
            continue;
        }
        let Ok(re) = Regex::new(&format!("(?i){pattern}")) else {
            continue;
        };
        let Some(values) = targets(rule.event().unwrap_or(""), tool, args) else {
            continue;
        };
        if values.iter().any(|v| v.len() <= 65_536 && re.is_match(v)) {
            let name = rule
                .name
                .as_deref()
                .or(loaded.file_name.as_deref())
                .unwrap_or("rule");
            let message = if loaded.body.is_empty() {
                "Policy matched."
            } else {
                loaded.body.as_str()
            };
            emit(&DecisionReply {
                decision: "block",
                reason: format!("Hookify rule {name}: {message}"),
            });
            return;
        }
    }
}
