pub mod push;
pub mod worktrunk;

use std::collections::HashMap;
use std::path::Path;

use crate::domains::guardrail::schemes::{LoadedRule, Rule, RuleFile};
use crate::shared::schemes::{EditItem, ToolInput};

pub const PROTECTED: &[&str] = &[
    ".eslintrc",
    ".eslintrc.js",
    ".eslintrc.cjs",
    ".eslintrc.json",
    ".eslintrc.yml",
    ".eslintrc.yaml",
    "eslint.config.js",
    "eslint.config.mjs",
    "eslint.config.cjs",
    "eslint.config.ts",
    "eslint.config.mts",
    "eslint.config.cts",
    ".prettierrc",
    ".prettierrc.js",
    ".prettierrc.cjs",
    ".prettierrc.json",
    ".prettierrc.yml",
    ".prettierrc.yaml",
    "prettier.config.js",
    "prettier.config.cjs",
    "prettier.config.mjs",
    "biome.json",
    "biome.jsonc",
    ".ruff.toml",
    "ruff.toml",
    ".shellcheckrc",
    ".stylelintrc",
    ".stylelintrc.json",
    ".stylelintrc.yml",
    ".markdownlint.json",
    ".markdownlint.yaml",
    ".markdownlintrc",
    "lint-ratchet-baseline.json",
];
pub const EDIT_TOOLS: &[&str] = &[
    "patch",
    "write_file",
    "edit",
    "edit_file",
    "write",
    "apply_patch",
    "str_replace_editor",
];

pub fn warn(message: &str) {
    eprintln!("[foundation-config-protection] {message}")
}
fn frontmatter(text: &str) -> Option<(HashMap<String, String>, String)> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let mut map = HashMap::new();
    let mut body = String::new();
    let mut ended = false;
    for line in lines {
        if !ended && line.trim() == "---" {
            ended = true;
            continue;
        }
        if ended {
            body.push_str(line);
            body.push('\n');
            continue;
        }
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            return None;
        }
        let (key, val) = line.split_once(':')?;
        let key = key.trim();
        let mut val = val.trim().to_string();
        if key.is_empty()
            || !key.chars().all(|c| c.is_ascii_lowercase() || c == '_')
            || map.contains_key(key)
            || val.starts_with(['[', '{', '|', '>'])
        {
            return None;
        }
        if val.len() >= 2
            && ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
        {
            val = val[1..val.len() - 1].to_string();
        }
        if let Some((before, _)) = val.split_once(" #") {
            val = before.trim().to_string();
        }
        map.insert(key.to_string(), val);
    }
    if ended {
        Some((map, body.trim().to_string()))
    } else {
        None
    }
}

pub fn parse_rule(text: &str) -> Option<(Rule, String)> {
    let (mut map, body) = frontmatter(text)?;
    let rule = Rule {
        action: map.remove("action"),
        enabled: map.remove("enabled"),
        event: map.remove("event"),
        name: map.remove("name"),
        pattern: map.remove("pattern"),
    };
    Some((rule, body))
}

pub fn load_rule(file: RuleFile) -> Option<LoadedRule> {
    let (rule, body) = parse_rule(&file.text)?;
    Some(LoadedRule {
        body,
        file_name: file.file_name,
        rule,
    })
}

fn nonempty(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn edit_paths(items: &Option<Vec<crate::shared::schemes::Lenient<EditItem>>>) -> Vec<String> {
    items
        .iter()
        .flatten()
        .filter_map(|item| item.0.as_ref())
        .flat_map(|item| [&item.path, &item.file_path, &item.file_path_camel])
        .filter_map(nonempty)
        .collect()
}

pub fn config_candidates(input: &ToolInput) -> Vec<String> {
    let mut out: Vec<String> = [
        &input.path,
        &input.file_path,
        &input.file_path_camel,
        &input.target,
        &input.filename,
        &input.notebook_path,
    ]
    .into_iter()
    .filter_map(nonempty)
    .collect();
    out.extend(edit_paths(&input.edits));
    out.extend(edit_paths(&input.operations));
    out
}

pub fn is_protected_name(path: &str) -> bool {
    let base = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    PROTECTED.contains(&base.to_lowercase().as_str())
}

pub fn base_name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
}

pub fn gateguard_paths(input: &ToolInput) -> Vec<String> {
    let mut out: Vec<String> = [&input.path, &input.file_path, &input.file_path_camel]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    out.extend(
        input
            .edits
            .iter()
            .flatten()
            .filter_map(|item| item.0.as_ref())
            .filter_map(|item| item.file_path.clone()),
    );
    out.sort();
    out.dedup();
    out
}

pub fn is_gateguard_write_tool(name: &str) -> bool {
    [
        "edit",
        "edit_file",
        "write",
        "write_file",
        "patch",
        "apply_patch",
        "str_replace_editor",
        "Edit",
        "Write",
        "MultiEdit",
        "NotebookEdit",
    ]
    .contains(&name)
}

pub fn is_sensitive_path(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    lower.contains(".env") || lower.contains("secret") || lower.contains("credential")
}

const AD_HOC: &[&str] = &[
    "NOTES",
    "TODO",
    "SCRATCH",
    "TEMP",
    "DRAFT",
    "BRAINSTORM",
    "SPIKE",
    "DEBUG",
    "WIP",
];
const STRUCTURED_DIRS: &[&str] = &[
    "docs/",
    ".claude/",
    ".github/",
    "commands/",
    "skills/",
    "benchmarks/",
    "templates/",
    ".history/",
    "memory/",
];

pub fn is_ad_hoc_doc(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let Some((base, ext)) = normalized.rsplit_once('.') else {
        return false;
    };
    if !matches!(ext, "md" | "txt") || STRUCTURED_DIRS.iter().any(|dir| normalized.contains(dir)) {
        return false;
    }
    let filename = base.rsplit('/').next().unwrap_or(base);
    AD_HOC.contains(&filename)
}

pub fn doc_path(input: &ToolInput) -> Option<&str> {
    [&input.file_path, &input.path, &input.target_file]
        .into_iter()
        .find_map(|p| p.as_deref())
}

#[cfg(test)]
mod tests {
    use super::is_ad_hoc_doc;

    #[test]
    fn detects_expected_ad_hoc_basename() {
        assert!(is_ad_hoc_doc("/tmp/NOTES.md"));
        assert!(!is_ad_hoc_doc("/repo/docs/NOTES.md"));
    }
}
