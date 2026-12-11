use super::schemes::CodexAuth;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;

const MAX_SPEC: u64 = 4 * 1024 * 1024;

pub fn read_spec(path: &str) -> Result<serde_json::Value, String> {
    let mut raw = String::new();
    let result = if path == "-" {
        std::io::stdin().take(MAX_SPEC + 1).read_to_string(&mut raw)
    } else {
        std::fs::File::open(path).and_then(|f| f.take(MAX_SPEC + 1).read_to_string(&mut raw))
    };
    result.map_err(|e| format!("cannot read spec: {e}"))?;
    if raw.len() as u64 > MAX_SPEC {
        return Err("spec is too large".into());
    }
    serde_json::from_str(&raw).map_err(|e| format!("spec is not valid JSON: {e}"))
}

fn dotenv_values() -> HashMap<String, String> {
    const ALLOWED: &[&str] = &[
        "TYPESAFE_API_KEY",
        "TYPESAFE_BASE_URL",
        "MS_DECISION_ENDPOINT",
    ];
    let home = env_without_dotenv("HERMES_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|p| p.join(".hermes"))
        })
        .or_else(|| std::env::home_dir().map(|p| p.join(".hermes")));
    let Some(path) = home.map(|p| p.join(".env")) else {
        return Default::default();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return Default::default();
    };
    let mut values = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
        let Some((name, raw)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if !ALLOWED.contains(&name) {
            continue;
        }
        if let Some(value) = dotenv_value(raw.trim()) {
            if !value.trim().is_empty() {
                values.insert(name.to_string(), value);
            }
        }
    }
    values
}

fn dotenv_value(raw: &str) -> Option<String> {
    if let Some(rest) = raw.strip_prefix('\'') {
        let end = rest.find('\'')?;
        let tail = rest[end + 1..].trim();
        return (tail.is_empty() || tail.starts_with('#')).then(|| rest[..end].to_string());
    }
    if let Some(rest) = raw.strip_prefix('"') {
        let mut value = String::new();
        let mut escaped = false;
        let mut end = None;
        for (i, c) in rest.char_indices() {
            if escaped {
                value.push(match c {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    other => other,
                });
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                end = Some(i + c.len_utf8());
                break;
            } else {
                value.push(c);
            }
        }
        let tail = rest.get(end?..)?.trim();
        return (tail.is_empty() || tail.starts_with('#')).then_some(value);
    }
    Some(
        raw.split_once(" #")
            .map_or(raw, |(v, _)| v)
            .trim()
            .to_string(),
    )
}

pub fn env_without_dotenv(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

pub fn env(name: &str) -> Option<String> {
    env_without_dotenv(name).or_else(|| dotenv_values().remove(name))
}

pub fn auth_env(names: &[&str]) -> Option<(String, String)> {
    for name in names {
        if let Some(value) = env_without_dotenv(name) {
            return Some(((*name).to_string(), value));
        }
    }
    let values = dotenv_values();
    names.iter().find_map(|name| {
        values
            .get(*name)
            .cloned()
            .map(|value| ((*name).to_string(), value))
    })
}

pub fn openai_api_key(dry_run: bool) -> Result<String, String> {
    std::env::var("OPENAI_API_KEY_DECISIONS")
        .ok()
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
        .or_else(|| dry_run.then(String::new))
        .ok_or_else(|| "OPENAI_API_KEY_DECISIONS is not set".into())
}

fn codex_auth_path() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".codex"))
        })
        .map(|home| home.join("auth.json"))
}

pub fn codex_token() -> Result<String, String> {
    codex_auth_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|contents| serde_json::from_str::<CodexAuth>(&contents).ok())
        .and_then(|auth| auth.tokens)
        .and_then(|tokens| tokens.access_token)
        .filter(|token| !token.trim().is_empty())
        .ok_or_else(|| "Codex sign-in not found (run `codex login`)".into())
}

pub fn timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

pub fn append(
    log: &str,
    command: &str,
    probability: Option<f64>,
    verdict: &str,
    reason: &str,
    ts: u64,
) {
    let entry = serde_json::json!({
        "ts": format!("{ts}"),
        "command": command,
        "p": probability,
        "verdict": verdict,
        "reason": reason,
    });
    if let Some(parent) = std::path::Path::new(log).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
    {
        let _ = writeln!(file, "{entry}");
    }
}
