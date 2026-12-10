use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::shared::schemes::{lenient, Lenient, RequestId};

/// `cost_tracker` 状態ファイルの一行。`kind` で種別を分ける。
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CostRow {
    ApiUsage(ApiUsage),
    SessionTotal(SessionTotal),
}

/// 1 回の API 呼び出しの利用量。
#[derive(Debug, Serialize, Deserialize)]
pub struct ApiUsage {
    #[serde(default, deserialize_with = "lenient")]
    pub api_request_id: Option<RequestId>,
    #[serde(default)]
    pub cache_read_tokens: u64,
    #[serde(default)]
    pub cache_write_tokens: u64,
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default, deserialize_with = "lenient")]
    pub model: Option<String>,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default, deserialize_with = "lenient")]
    pub session_id: Option<String>,
}

/// セッションごとの累計。読み取り時は欠けた項目を報告するため Option で受ける。
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SessionTotal {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub cache_read_tokens: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub cache_write_tokens: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub cost_status: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub cost_unavailable_reason: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub estimated_cost_usd: Option<f64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub input_tokens: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub model: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub models: Option<Vec<Lenient<String>>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub output_tokens: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub session_id: Option<String>,
}

/// `model-pricing.json` の 1 モデル分。単価は 100 万トークンあたり USD。
#[derive(Debug, Default, Deserialize)]
pub struct ModelPrice {
    #[serde(default, deserialize_with = "lenient")]
    pub input_usd_per_million: Option<f64>,
    #[serde(default, deserialize_with = "lenient")]
    pub output_usd_per_million: Option<f64>,
    #[serde(default, deserialize_with = "lenient")]
    pub cache_write_usd_per_million: Option<f64>,
    #[serde(default, deserialize_with = "lenient")]
    pub cache_read_usd_per_million: Option<f64>,
}

pub type PriceTable = HashMap<String, Lenient<ModelPrice>>;

/// `mcp-health` 状態ファイルの一行。
#[derive(Debug, Serialize, Deserialize)]
pub struct McpFailure {
    #[serde(default, deserialize_with = "lenient")]
    pub failed_at_ms: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    pub server: Option<String>,
}

/// `continuous-learning-observations.jsonl` の一行。
#[derive(Serialize)]
pub struct Observation {
    pub event: &'static str,
    pub tool_name: String,
}

/// 継続学習設定 `config.json` のうち参照する部分。
#[derive(Default, Deserialize)]
pub struct ObserverConfig {
    #[serde(default, deserialize_with = "lenient")]
    pub observer: Option<ObserverSection>,
}

#[derive(Default, Deserialize)]
pub struct ObserverSection {
    #[serde(default, deserialize_with = "lenient")]
    pub enabled: Option<bool>,
}

/// ガバナンス監査イベント。キー順は従来出力（辞書順）。
#[derive(Serialize)]
pub struct GovernanceEvent<'a> {
    #[serde(rename = "eventType")]
    pub event_type: &'static str,
    pub id: String,
    pub payload: GovernancePayload<'a>,
    pub resolution: Option<String>,
    #[serde(rename = "resolvedAt")]
    pub resolved_at: Option<String>,
    #[serde(rename = "sessionId")]
    pub session_id: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum GovernancePayload<'a> {
    Secret {
        #[serde(rename = "hookPhase")]
        hook_phase: &'static str,
        location: &'static str,
        #[serde(rename = "secretTypes")]
        secret_types: Vec<&'static str>,
        severity: &'static str,
        #[serde(rename = "toolName")]
        tool_name: &'a str,
    },
    Policy {
        #[serde(rename = "hookPhase")]
        hook_phase: &'static str,
        reason: &'static str,
        severity: &'static str,
        #[serde(rename = "toolName")]
        tool_name: &'a str,
    },
    Approval {
        #[serde(rename = "hookPhase")]
        hook_phase: &'static str,
        #[serde(rename = "matchedPatterns")]
        matched_patterns: Vec<&'static str>,
        severity: &'static str,
        #[serde(rename = "toolName")]
        tool_name: &'a str,
    },
}
