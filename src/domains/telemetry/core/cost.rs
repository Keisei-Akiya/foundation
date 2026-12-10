use std::collections::BTreeSet;

use crate::domains::telemetry::schemes::{ApiUsage, PriceTable, SessionTotal};
use crate::shared::schemes::{HookPayload, Lenient, Usage};

fn first(values: &[Option<u64>]) -> u64 {
    values.iter().find_map(|v| *v).unwrap_or(0)
}

/// Hermes の `post_api_request` ペイロードから 1 回分の利用量を作る。
pub fn usage_record(payload: &HookPayload) -> ApiUsage {
    let default = Usage::default();
    let usage = payload.usage.as_ref().unwrap_or(&default);
    let raw_input = first(&[usage.prompt_tokens, usage.input_tokens]);
    let cache_read = first(&[usage.cache_read_input_tokens, usage.cached_tokens]);
    // OpenAI-style prompt_tokens includes cached_tokens. Anthropic's input_tokens
    // reports uncached input, while cache read/write counts are separate.
    let input_tokens = if usage.prompt_tokens.is_some() && usage.cached_tokens.is_some() {
        raw_input.saturating_sub(cache_read)
    } else {
        raw_input
    };
    ApiUsage {
        api_request_id: payload.api_request_id.clone(),
        cache_read_tokens: cache_read,
        cache_write_tokens: usage.cache_creation_input_tokens.unwrap_or(0),
        input_tokens,
        model: Some(
            payload
                .response_model
                .clone()
                .or_else(|| payload.model.clone())
                .unwrap_or_else(|| "unknown".to_owned()),
        ),
        output_tokens: first(&[usage.completion_tokens, usage.output_tokens]),
        session_id: Some(payload.session().to_owned()),
    }
}

/// セッションの API 利用量を合算し、設定済みの単価があれば費用を見積もる。
pub fn session_total(session: &str, rows: &[&ApiUsage], prices: &PriceTable) -> SessionTotal {
    let (mut input, mut output, mut cache_write, mut cache_read) = (0u64, 0u64, 0u64, 0u64);
    let mut model = "unknown";
    let mut models = BTreeSet::new();
    let mut cost = 0.0_f64;
    let mut unavailable_reason = None;
    for row in rows {
        input += row.input_tokens;
        output += row.output_tokens;
        cache_write += row.cache_write_tokens;
        cache_read += row.cache_read_tokens;
        if let Some(m) = row.model.as_deref() {
            model = m;
            models.insert(m);
        }
        let rates = row
            .model
            .as_deref()
            .and_then(|name| prices.get(name))
            .and_then(|p| p.0.as_ref());
        let input_rate = rates.and_then(|r| r.input_usd_per_million);
        let output_rate = rates.and_then(|r| r.output_usd_per_million);
        let cache_write_rate = rates.and_then(|r| r.cache_write_usd_per_million);
        let cache_read_rate = rates.and_then(|r| r.cache_read_usd_per_million);
        if !matches!((input_rate, output_rate), (Some(i), Some(o)) if i >= 0.0 && o >= 0.0) {
            unavailable_reason.get_or_insert("unknown_model_price");
        } else if (row.cache_write_tokens > 0 && !cache_write_rate.is_some_and(|rate| rate >= 0.0))
            || (row.cache_read_tokens > 0 && !cache_read_rate.is_some_and(|rate| rate >= 0.0))
        {
            unavailable_reason.get_or_insert("unknown_cache_price");
        } else {
            cost += row.input_tokens as f64 * input_rate.unwrap_or(0.0) / 1_000_000.0;
            cost += row.output_tokens as f64 * output_rate.unwrap_or(0.0) / 1_000_000.0;
            cost += row.cache_write_tokens as f64 * cache_write_rate.unwrap_or(0.0) / 1_000_000.0;
            cost += row.cache_read_tokens as f64 * cache_read_rate.unwrap_or(0.0) / 1_000_000.0;
        }
    }
    let calculated = unavailable_reason.is_none();
    SessionTotal {
        cache_read_tokens: Some(cache_read),
        cache_write_tokens: Some(cache_write),
        cost_status: Some(
            if calculated {
                "calculated"
            } else {
                "unavailable"
            }
            .to_owned(),
        ),
        cost_unavailable_reason: unavailable_reason.map(str::to_owned),
        estimated_cost_usd: calculated.then_some(cost),
        input_tokens: Some(input),
        model: Some(model.to_owned()),
        models: Some(
            models
                .into_iter()
                .map(|m| Lenient(Some(m.to_owned())))
                .collect(),
        ),
        output_tokens: Some(output),
        session_id: Some(session.to_owned()),
    }
}

/// 累計 1 件を `cost-report` の 1 行にする。
pub fn report_line(session: &str, row: &SessionTotal) -> String {
    let invalid = |why: &str| format!("{session}\tinvalid/incomplete record ({why})");
    let Some(input) = row.input_tokens else {
        return invalid("missing input token count");
    };
    let Some(output) = row.output_tokens else {
        return invalid("missing output token count");
    };
    let Some(status) = row.cost_status.as_deref() else {
        return invalid("missing cost status");
    };
    let models: Vec<&str> = row
        .models
        .iter()
        .flatten()
        .filter_map(|m| m.0.as_deref())
        .collect();
    let model = if models.len() > 1 {
        format!("multiple models: {}", models.join(", "))
    } else {
        row.model.as_deref().unwrap_or("unknown").to_owned()
    };
    match status {
        "calculated" => {
            let Some(cost) = row.estimated_cost_usd else {
                return invalid("missing estimated cost");
            };
            if !cost.is_finite() || cost < 0.0 {
                return invalid("invalid estimated cost");
            }
            format!("{session}\t{model}\t{input}\t{output}\t${cost:.8}")
        }
        "unavailable" => {
            let Some(reason) = row.cost_unavailable_reason.as_deref() else {
                return invalid("missing unavailable reason");
            };
            let reason = match reason {
                "unknown_cache_price" => "No configured cache price for this model",
                "unknown_model_price" => "No configured price for this model",
                _ => "Price unavailable (check model-pricing.json)",
            };
            format!("{session}\t{model}\t{input}\t{output}\tunavailable: {reason}")
        }
        _ => invalid("unknown cost status"),
    }
}

#[cfg(test)]
mod tests {
    use super::usage_record;
    use crate::domains::telemetry::schemes::ApiUsage;
    use crate::shared::schemes::HookPayload;
    use serde_json::json;

    fn record(value: serde_json::Value) -> ApiUsage {
        usage_record(&HookPayload::parse(&value))
    }

    #[test]
    fn subtracts_cached_tokens_in_prompt_total_to_avoid_double_charging() {
        let row = record(json!({"session_id":"s1", "model":"m1", "usage":{
            "prompt_tokens":100, "completion_tokens":4, "cached_tokens":30
        }}));
        assert_eq!(row.input_tokens, 70);
        assert_eq!(row.cache_read_tokens, 30);
    }

    #[test]
    fn leaves_provider_net_input_tokens_unchanged_when_cache_is_separate() {
        let row = record(json!({"session_id":"s1", "model":"m1", "usage":{
            "input_tokens":70, "output_tokens":4, "cache_read_input_tokens":30
        }}));
        assert_eq!(row.input_tokens, 70);
        assert_eq!(row.cache_read_tokens, 30);
    }

    #[test]
    fn records_usage_without_adding_an_unconfigured_price() {
        let row = record(json!({"session_id":"s1", "response_model":"m1", "usage":{
            "input_tokens":10, "output_tokens":4,
            "cache_creation_input_tokens":2, "cache_read_input_tokens":3
        }}));
        assert_eq!(row.model.as_deref(), Some("m1"));
        assert_eq!(row.input_tokens, 10);
        assert_eq!(row.output_tokens, 4);
        assert_eq!(row.cache_write_tokens, 2);
        assert_eq!(row.cache_read_tokens, 3);
    }
}
