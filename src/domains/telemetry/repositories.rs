use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::domains::telemetry::schemes::{
    ApiUsage, CostRow, McpFailure, Observation, ObserverConfig, PriceTable, SessionTotal,
};
use crate::shared::state::StateStore;

const COST: &str = "cost_tracker";
const MCP_HEALTH: &str = "mcp-health";

pub fn cost_rows(store: &StateStore) -> Vec<CostRow> {
    store.read(COST).unwrap_or_default()
}

pub fn append_usage(store: &StateStore, row: ApiUsage) {
    let _ = store.append(COST, &CostRow::ApiUsage(row));
}

pub fn append_total(store: &StateStore, row: SessionTotal) {
    let _ = store.append(COST, &CostRow::SessionTotal(row));
}

pub fn prices(store: &StateStore) -> PriceTable {
    fs::read(store.root().join("model-pricing.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn mcp_failures(store: &StateStore) -> Vec<McpFailure> {
    store.read(MCP_HEALTH).unwrap_or_default()
}

pub fn append_mcp_failure(store: &StateStore, record: &McpFailure) {
    let _ = store.append(MCP_HEALTH, record);
}

/// 継続学習のオブザーバが有効か（無効マーカーが無く、設定で `observer.enabled` が真）。
pub fn observer_enabled(home: &Path) -> bool {
    if home.join("continuous-learning-v2/disabled").exists() {
        return false;
    }
    let path = std::env::var_os("CLV2_CONFIG")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| home.join("continuous-learning-v2/config.json"));
    let Ok(data) = fs::read(path) else {
        return false;
    };
    serde_json::from_slice::<ObserverConfig>(&data)
        .ok()
        .and_then(|c| c.observer)
        .and_then(|o| o.enabled)
        .unwrap_or(false)
}

pub fn append_observation(home: &Path, record: &Observation) {
    let path = home.join("plugin-data/foundation/continuous-learning-observations.jsonl");
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) else {
        return;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    if let Ok(line) = serde_json::to_string(record) {
        let _ = writeln!(file, "{line}");
    }
}

/// ファイルが上限以下なら中身を読む。
pub fn read_small_file(path: &Path, limit: u64) -> Option<String> {
    if path.metadata().ok()?.len() > limit {
        return None;
    }
    fs::read_to_string(path).ok()
}
