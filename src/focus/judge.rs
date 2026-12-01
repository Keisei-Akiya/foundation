//! `foundation decide` の応答から focus か「人間へ戻す」かを決める純粋な判定（#208）。
//!
//! 候補は host が持つ `Focus` の4つだけで、`foundation decide` は各候補が当てはまる確率を答えるだけである。
//! 閾値は `intake-hint`（ADR 0003）の値を仮に流用している。実測してから見直す。

use serde_json::{json, Map, Value};

/// この確率以上なら、その focus が当てはまるとみなす。
const FLAG_AT: f64 = 0.5;
/// この帯に入った候補が1つでもあれば低信頼として人間へ戻す（両端を含む）。
const LOW: f64 = 0.35;
const HIGH: f64 = 0.65;

#[derive(Clone, Copy)]
enum Focus {
    Inspect,
    Implement,
    Verify,
    Answer,
}

impl Focus {
    const ALL: [Focus; 4] = [
        Focus::Inspect,
        Focus::Implement,
        Focus::Verify,
        Focus::Answer,
    ];

    /// `questions.json` の質問名と、結果の `focus` 値に使う。
    fn name(self) -> &'static str {
        match self {
            Focus::Inspect => "inspect",
            Focus::Implement => "implement",
            Focus::Verify => "verify",
            Focus::Answer => "answer",
        }
    }
}

fn human(reason: &str, probabilities: Option<Map<String, Value>>) -> Value {
    match probabilities {
        Some(p) => json!({"route": "human", "reason": reason, "probabilities": p}),
        None => json!({"route": "human", "reason": reason}),
    }
}

/// `foundation decide` の応答本文を受け取り、結果を返す。
/// 判断できない入力（JSON でない、質問の欠け、範囲外の確率）は `undecidable` とする。
/// 帯の中の確率がある、どれも当てはまらない、複数が当てはまる、のときは `low_confidence` とする。
pub(super) fn judge(response: &str) -> Value {
    let Ok(parsed) = serde_json::from_str::<Value>(response) else {
        return human("undecidable", None);
    };
    let Some(answers) = parsed.get("answers").and_then(Value::as_object) else {
        return human("undecidable", None);
    };
    let scored: Option<Vec<(Focus, f64)>> = Focus::ALL
        .iter()
        .map(|f| {
            answers
                .get(f.name())
                .and_then(|a| a.get("noul"))
                .and_then(Value::as_f64)
                .filter(|p| (0.0..=1.0).contains(p))
                .map(|p| (*f, p))
        })
        .collect();
    let Some(scored) = scored else {
        return human("undecidable", None);
    };
    let probabilities: Map<String, Value> = scored
        .iter()
        .map(|(f, p)| (f.name().into(), json!(p)))
        .collect();

    if scored.iter().any(|(_, p)| (LOW..=HIGH).contains(p)) {
        return human("low_confidence", Some(probabilities));
    }
    let chosen: Vec<Focus> = scored
        .iter()
        .filter(|(_, p)| *p >= FLAG_AT)
        .map(|(f, _)| *f)
        .collect();
    match chosen[..] {
        [only] => json!({"route": "hint", "focus": only.name(), "probabilities": probabilities}),
        _ => human("low_confidence", Some(probabilities)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(inspect: f64, implement: f64, verify: f64, answer: f64) -> String {
        json!({"answers": {
            "inspect": {"noul": inspect},
            "implement": {"noul": implement},
            "verify": {"noul": verify},
            "answer": {"noul": answer},
        }})
        .to_string()
    }

    #[test]
    fn one_clear_focus_is_a_hint() {
        let cases = [
            ((0.9, 0.05, 0.1, 0.02), "inspect"),
            ((0.05, 0.9, 0.1, 0.02), "implement"),
            ((0.05, 0.1, 0.9, 0.02), "verify"),
            ((0.05, 0.1, 0.02, 0.9), "answer"),
        ];
        for ((a, b, c, d), want) in cases {
            let v = judge(&response(a, b, c, d));
            assert_eq!(v["route"], "hint", "{want}");
            assert_eq!(v["focus"], want);
        }
    }

    #[test]
    fn band_edges_are_low_confidence_and_just_outside_is_not() {
        for p in [0.35, 0.5, 0.65] {
            let v = judge(&response(0.9, p, 0.02, 0.02));
            assert_eq!(v["route"], "human", "p={p}");
            assert_eq!(v["reason"], "low_confidence");
            assert_eq!(v["probabilities"]["implement"], p);
            assert!(v.get("focus").is_none());
        }
        for p in [0.3499, 0.6501] {
            let v = judge(&response(0.02, p, 0.02, 0.02));
            let want = if p > HIGH { "hint" } else { "human" };
            assert_eq!(v["route"], want, "p={p}");
        }
    }

    #[test]
    fn none_or_several_flagged_returns_human() {
        for (a, b, c, d) in [
            (0.1, 0.1, 0.1, 0.1),
            (0.9, 0.9, 0.1, 0.1),
            (0.9, 0.9, 0.9, 0.9),
        ] {
            let v = judge(&response(a, b, c, d));
            assert_eq!(v["route"], "human");
            assert_eq!(v["reason"], "low_confidence");
        }
    }

    #[test]
    fn malformed_responses_are_undecidable() {
        let missing = json!({"answers": {"inspect": {"noul": 0.9}}}).to_string();
        let not_number = json!({"answers": {
            "inspect": {"noul": "high"}, "implement": {"noul": 0.1},
            "verify": {"noul": 0.1}, "answer": {"noul": 0.1}}})
        .to_string();
        for body in [
            "not json".to_string(),
            "{}".to_string(),
            missing,
            not_number,
            response(0.9, 1.5, 0.1, 0.1),
            response(0.9, -0.1, 0.1, 0.1),
        ] {
            let v = judge(&body);
            assert_eq!(v["route"], "human", "{body}");
            assert_eq!(v["reason"], "undecidable", "{body}");
        }
    }
}
