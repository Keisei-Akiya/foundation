use regex::Regex;

pub const MAX_TEXT: usize = 1_048_576;

pub fn matches_secret(text: &str) -> Vec<&'static str> {
    let patterns: &[(&str, &str)] = &[
        ("aws_key", r"(?i)(AKIA|ASIA)[A-Z0-9]{16}"),
        (
            "private_key",
            r"-----BEGIN (RSA |EC |DSA )?PRIVATE KEY-----",
        ),
        ("github_token", r"gh[pousr]_[A-Za-z0-9_]{36,}"),
        (
            "jwt",
            r"eyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}",
        ),
        (
            "generic_secret",
            r#"(?i)(secret|password|token|api[_-]?key)\s*[:=]\s*[\"'][^\"']{8,}"#,
        ),
    ];
    patterns
        .iter()
        .filter_map(|(name, pattern)| Regex::new(pattern).ok()?.is_match(text).then_some(*name))
        .collect()
}

pub fn sensitive_path(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    p.contains(".env")
        || p.contains("credential")
        || p.contains("secret.")
        || p.ends_with(".pem")
        || p.ends_with(".key")
        || p.contains("id_rsa")
}

const DANGEROUS: &[&str] = &[
    "git\\s+push\\s+.*--force",
    "git\\s+reset\\s+--hard",
    "rm\\s+-rf?\\s",
    "drop\\s+(table|database)",
    "delete\\s+from\\s+\\w+\\s*(;|$)",
];

/// 承認が要りそうな破壊的コマンドのパターンのうち、一致したもの。
pub fn dangerous_patterns(command: &str) -> Vec<&'static str> {
    let lower = command.to_ascii_lowercase();
    DANGEROUS
        .iter()
        .filter(|p| Regex::new(p).is_ok_and(|r| r.is_match(&lower)))
        .copied()
        .collect()
}

pub fn is_shell_tool(tool: &str) -> bool {
    matches!(tool.to_ascii_lowercase().as_str(), "bash" | "terminal")
}

#[cfg(test)]
mod tests {
    use super::{matches_secret, sensitive_path};

    #[test]
    fn detects_secret_categories_without_emitting_secret_values() {
        assert_eq!(
            matches_secret(r#"{"token":"ghp_abcdefghijklmnopqrstuvwxyz0123456789AB"}"#),
            vec!["github_token"]
        );
        assert!(matches_secret("ordinary text").is_empty());
    }

    #[test]
    fn detects_sensitive_paths_without_flagging_regular_docs() {
        assert!(sensitive_path("/home/user/.env.production"));
        assert!(sensitive_path("/tmp/server.pem"));
        assert!(!sensitive_path("/repo/README.md"));
    }
}
