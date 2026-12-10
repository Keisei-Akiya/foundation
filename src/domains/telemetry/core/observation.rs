use regex::Regex;

pub const EDIT_TOOLS: &[&str] = &[
    "write_file",
    "patch",
    "edit",
    "edit_file",
    "write",
    "apply_patch",
    "str_replace_editor",
    "Edit",
    "Write",
    "MultiEdit",
];

pub const WEB_EXTENSIONS: &[&str] = &[
    "js", "jsx", "ts", "tsx", "astro", "css", "html", "scss", "svelte", "vue",
];

pub const MAX_SOURCE_BYTES: u64 = 2_000_000;

/// 編集後のソースに含まれる、品質上の注意点。
pub fn signals(source: &str) -> Vec<&'static str> {
    let checks: [(&str, &str); 3] = [
        (
            r"\bconsole\s*\.\s*(?:log|debug|info)\s*\(",
            "console logging",
        ),
        (r"(?i)#(?:000|fff)(?:fff)?\b", "literal black/white color"),
        (
            r"(?i)\b(?:Arial|Helvetica|sans-serif)\b",
            "generic font family",
        ),
    ];
    checks
        .into_iter()
        .filter(|(pattern, _)| Regex::new(pattern).unwrap().is_match(source))
        .map(|(_, label)| label)
        .collect()
}

/// 観測ログに残してよいツール名（英数字・`_`・`-` のみ、64 文字以内）。
pub fn safe_tool_name(value: &str) -> Option<String> {
    let name = value.trim();
    if name.is_empty()
        || name.len() > 64
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
    {
        return None;
    }
    Some(name.to_ascii_lowercase())
}
