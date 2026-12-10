use std::path::Path;

use crate::domains::guardrail::core::parse_rule;
use crate::domains::guardrail::schemes::{GateguardRecord, LoadedRule};
use crate::shared::state::StateStore;

const GATEGUARD: &str = "gateguard";
const MAX_RULES: usize = 64;
const MAX_RULE_BYTES: u64 = 16_384;

/// `<cwd>/.claude/hookify.*.local.md` を名前順に読む。シンボリックリンクと大きなファイルは無視する。
pub fn load_rules(cwd: &Path) -> Vec<LoadedRule> {
    let dir = cwd.join(".claude");
    if dir.is_symlink() || !dir.is_dir() {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with("hookify.") && s.ends_with(".local.md"))
        })
        .collect();
    paths.sort();
    paths.truncate(MAX_RULES);
    paths
        .into_iter()
        .filter(|path| {
            !path.is_symlink()
                && !path
                    .metadata()
                    .map(|m| m.len() > MAX_RULE_BYTES)
                    .unwrap_or(true)
        })
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let (rule, body) = parse_rule(&text)?;
            let file_name = path.file_name().and_then(|s| s.to_str()).map(str::to_owned);
            Some(LoadedRule {
                body,
                file_name,
                rule,
            })
        })
        .collect()
}

pub fn gateguard_seen(store: &StateStore, key: &str) -> bool {
    store
        .read::<GateguardRecord>(GATEGUARD)
        .unwrap_or_default()
        .iter()
        .any(|r| r.key == key)
}

pub fn gateguard_mark(store: &StateStore, record: &GateguardRecord) -> std::io::Result<()> {
    store.append(GATEGUARD, record)
}

/// ファイルが存在し、ハードリンクで複数名を持つか。
pub fn is_hard_linked(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(path)
            .map(|m| m.nlink() > 1)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}
