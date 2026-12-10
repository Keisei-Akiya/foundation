use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::domains::session::schemes::{MarkerEntry, MarkerRecord, SkillRun};

const MARKERS: &str = "session-markers.jsonl";
const SKILL_RUNS: &str = "skill-runs.jsonl";

fn data_dir() -> Option<PathBuf> {
    let home = std::env::var("HERMES_HOME").ok()?;
    Some(Path::new(&home).join("plugin-data/foundation"))
}

/// 所有者のみ読み書きできる状態ディレクトリを用意する。
fn private_dir() -> Option<PathBuf> {
    let dir = data_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    Some(dir)
}

fn append_line<T: Serialize>(file: &str, record: &T) {
    let Some(dir) = private_dir() else {
        return;
    };
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if let (Ok(mut handle), Ok(line)) =
        (options.open(dir.join(file)), serde_json::to_string(record))
    {
        let _ = writeln!(handle, "{line}");
    }
}

pub fn append_marker(record: &MarkerRecord) {
    append_line(MARKERS, record);
}

pub fn append_skill_run(record: &SkillRun) {
    append_line(SKILL_RUNS, record);
}

pub fn read_markers() -> Option<Vec<MarkerEntry>> {
    let contents = std::fs::read_to_string(data_dir()?.join(MARKERS)).ok()?;
    Some(
        contents
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect(),
    )
}

/// `compact-summary` 機能が有効（`.enabled` があり `.disabled` が無い）なら HERMES_HOME を返す。
pub fn enabled_home(store: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HERMES_HOME")?;
    if home.is_empty() {
        return None;
    }
    let home = Path::new(&home);
    let root = home.join("plugin-data/foundation");
    if root.join(format!("{store}.disabled")).is_file()
        || !root.join(format!("{store}.enabled")).is_file()
    {
        return None;
    }
    Some(home.to_path_buf())
}

pub fn has_file(dir: &Path, name: &str) -> bool {
    dir.join(name).is_file()
}
