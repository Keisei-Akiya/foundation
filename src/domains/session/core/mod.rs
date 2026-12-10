pub mod session_summary;

pub fn valid_id(v: &str, max: usize, extra: &str) -> bool {
    !v.is_empty()
        && v.len() <= max
        && v.split('/').all(|p| p != "." && p != "..")
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._".contains(c) || extra.contains(c))
}

use crate::domains::session::schemes::{MarkerEntry, SummaryRecord};
use crate::shared::schemes::{ToolInput, ToolResult};

pub const MARKER_NOTICE: &str = "The previous session was interrupted before it finalized. Its last turn may be incomplete; verify its state before continuing.";

pub const MIN_SESSION_LENGTH: usize = 10;
pub const COMPACT_THRESHOLD: u64 = 50;
const COMPACT_INTERVAL: u64 = 25;

/// スキル呼び出しの結果。
pub fn skill_outcome(
    status: &str,
    result: Option<&ToolResult>,
    error_message: bool,
) -> &'static str {
    let status = status.to_ascii_lowercase();
    let failed = result.is_some_and(|r| r.failed) || error_message;
    if failed || ["error", "failed", "failure", "timeout", "timed_out"].contains(&status.as_str()) {
        "failure"
    } else if ["ok", "success", "succeeded", "completed"].contains(&status.as_str()) {
        "success"
    } else {
        "unknown"
    }
}

/// スキルの識別子（優先順位順に最初の妥当な値）。
pub fn skill_id(input: &ToolInput) -> Option<&str> {
    [
        &input.skill_id,
        &input.skill_id_camel,
        &input.skill,
        &input.name,
        &input.command,
    ]
    .into_iter()
    .filter_map(|v| v.as_deref())
    .find(|v| valid_id(v, 128, "@/:-"))
}

pub fn skill_version(input: &ToolInput) -> &str {
    [
        &input.skill_version,
        &input.skill_version_camel,
        &input.version,
    ]
    .into_iter()
    .filter_map(|v| v.as_deref())
    .find(|v| valid_id(v, 64, "+-"))
    .unwrap_or("unknown")
}

/// 同じセッションの最新レコード。
pub fn last_record<'a>(records: &'a [SummaryRecord], id: &str) -> Option<&'a SummaryRecord> {
    records
        .iter()
        .rev()
        .find(|record| record.session_id.as_deref() == Some(id))
}

/// ツール呼び出し回数がコンパクト提案の節目か。
pub fn compact_checkpoint(count: u64) -> Option<String> {
    if count == COMPACT_THRESHOLD {
        Some(format!("[StrategicCompact] {count} tool calls reached - consider /compact if transitioning phases"))
    } else if count > COMPACT_THRESHOLD
        && (count - COMPACT_THRESHOLD).is_multiple_of(COMPACT_INTERVAL)
    {
        Some(format!("[StrategicCompact] {count} tool calls - good checkpoint for /compact if context is stale"))
    } else {
        None
    }
}

/// 直前の別セッションが正常終了していなければ通知文を返す。
pub fn previous_session_notice(records: &[MarkerEntry], current: &str) -> Option<&'static str> {
    let prior = records.iter().rev().find(|record| {
        record
            .session_id
            .as_deref()
            .is_some_and(|id| !id.is_empty() && id != current)
    })?;
    let id = prior.session_id.as_deref()?;
    let session_records: Vec<&MarkerEntry> = records
        .iter()
        .filter(|record| record.session_id.as_deref() == Some(id))
        .collect();
    let is = |record: &&MarkerEntry, name: &str| record.event.as_deref() == Some(name);
    let start = session_records
        .iter()
        .rposition(|record| is(record, "session:start:marker"))?;
    let events = &session_records[start..];
    if let Some(turn_end) = events
        .iter()
        .rev()
        .find(|record| is(record, "session:turn:end"))
    {
        if turn_end.interrupted == Some(true) {
            return Some(MARKER_NOTICE);
        }
    }
    let finalized = events.iter().any(|record| is(record, "session:end:marker"));
    (!finalized).then_some(MARKER_NOTICE)
}

/// 先頭の package manager を lockfile から判定する。
pub fn detect_package_manager(
    has_file: impl Fn(&str) -> bool,
) -> Option<(&'static str, &'static str)> {
    [
        ("bun", "bun.lockb"),
        ("bun", "bun.lock"),
        ("pnpm", "pnpm-lock.yaml"),
        ("yarn", "yarn.lock"),
        ("npm", "package-lock.json"),
        ("cargo", "Cargo.lock"),
        ("poetry", "poetry.lock"),
        ("uv", "uv.lock"),
        ("pip", "requirements.txt"),
        ("composer", "composer.lock"),
        ("bundler", "Gemfile.lock"),
    ]
    .into_iter()
    .find(|(_, lockfile)| has_file(lockfile))
}

#[cfg(test)]
mod tests {
    use super::last_record;
    use crate::domains::session::schemes::SummaryRecord;

    #[test]
    fn latest_record_is_scoped_to_the_session() {
        let records = vec![
            SummaryRecord::new("summary_saved", "a", Some("first".into())),
            SummaryRecord::new("summary_saved", "b", Some("other".into())),
            SummaryRecord::new("restore_pending", "a", None),
        ];
        assert_eq!(
            last_record(&records, "a").unwrap().event.as_deref(),
            Some("restore_pending")
        );
        assert_eq!(
            last_record(&records, "b").unwrap().summary.as_deref(),
            Some("other")
        );
    }
}
