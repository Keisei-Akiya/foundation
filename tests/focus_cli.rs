//! `foundation focus` の外から見える振る舞い。`foundation decide` の provider はモックサーバで代用する。
//! 発話は合成の短文だけを使う（実発話は置かない）。

mod common;

use common::{accept, reply};
use serde_json::{json, Value};
use std::{net::TcpListener, thread};

const INPUT: &str = r#"{"previous_ai_message":null,"user_message":"synthetic: read the config and tell me what it does"}"#;

fn home(name: &str) -> std::path::PathBuf {
    common::home("focus", name)
}

fn run(
    args: &[&str],
    stdin: &str,
    envs: &[(&str, &str)],
    h: &std::path::Path,
) -> (i32, String, String) {
    common::run("focus", args, stdin, envs, h)
}

fn parse(out: &str) -> Value {
    serde_json::from_str(out).unwrap_or_else(|e| panic!("stdout is not JSON: {e}: {out}"))
}

fn answers(inspect: f64, implement: f64, verify: f64, answer: f64) -> String {
    json!({"model":"decide-mock","answers":{
        "inspect":{"noul":inspect,"type":"noul"},
        "implement":{"noul":implement,"type":"noul"},
        "verify":{"noul":verify,"type":"noul"},
        "answer":{"noul":answer,"type":"noul"},
    }})
    .to_string()
}

/// decide の応答を返すモックを立てて CLI を 1 回呼ぶ。返り値は (終了コード, stdout, 送られた本文)。
fn with_decide(status: &'static str, body: String) -> (i32, String, Value) {
    let h = home("decide");
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let server = thread::spawn(move || {
        let mut s = accept(&l);
        let sent = common::request(&mut s).1;
        reply(&mut s, status, &body);
        sent
    });
    let (code, out, err) = run(
        &[],
        INPUT,
        &[
            ("FOUNDATION_DECIDE_PROVIDER", "typesafe"),
            ("TYPESAFE_BASE_URL", &base),
            ("TYPESAFE_API_KEY", "mock-key"),
        ],
        &h,
    );
    let sent = server.join().unwrap();
    assert!(!err.contains("mock-key") && !out.contains("mock-key"));
    (code, out, sent)
}

#[test]
fn clear_utterance_returns_one_focus_and_sends_four_questions() {
    let (c, o, sent) = with_decide("200 OK", answers(0.92, 0.05, 0.1, 0.03));
    assert_eq!(c, 0);
    let v = parse(&o);
    assert_eq!(v["route"], "hint");
    assert_eq!(v["focus"], "inspect");
    assert_eq!(v["probabilities"]["inspect"], 0.92);
    assert_eq!(
        sent["state"]["user_message"],
        "synthetic: read the config and tell me what it does"
    );
    let mut names: Vec<_> = sent["questions"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    names.sort();
    assert_eq!(names, ["answer", "implement", "inspect", "verify"]);
}

#[test]
fn ambiguous_responses_return_human_route() {
    for (a, b, c, d) in [
        (0.5, 0.02, 0.02, 0.02),
        (0.9, 0.9, 0.02, 0.02),
        (0.1, 0.1, 0.1, 0.1),
    ] {
        let (code, o, _) = with_decide("200 OK", answers(a, b, c, d));
        assert_eq!(code, 0);
        let v = parse(&o);
        assert_eq!(v["route"], "human", "{a} {b} {c} {d}");
        assert_eq!(v["reason"], "low_confidence");
        assert!(
            v.get("focus").is_none(),
            "人間へ戻すときは focus を返さない"
        );
    }
}

#[test]
fn decide_failure_and_malformed_response_return_human_route() {
    let (c, o, _) = with_decide("500 Internal Server Error", r#"{"detail":"boom"}"#.into());
    assert_eq!(c, 0);
    assert_eq!(parse(&o)["reason"], "undecidable");
    let (c, o, _) = with_decide(
        "200 OK",
        json!({"answers":{"inspect":{"noul":0.9}}}).to_string(),
    );
    assert_eq!(c, 0);
    assert_eq!(parse(&o)["reason"], "undecidable");
}

#[test]
fn invalid_input_is_rejected_before_any_request() {
    let h = home("invalid");
    for input in ["not json", "[]", "{}", r#"{"user_message":"  "}"#] {
        let (c, o, e) = run(&[], input, &[], &h);
        assert_eq!(c, 2, "input={input} stderr={e}");
        assert!(o.is_empty());
        assert!(e.contains("foundation focus"), "{e}");
    }
}

#[test]
fn dry_run_prints_the_four_questions_without_network_or_key() {
    let (c, o, e) = run(&["--dry-run"], INPUT, &[], &home("dry"));
    assert_eq!(c, 0, "{e}");
    let v = parse(&o);
    let names: Vec<_> = v["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["inspect", "implement", "verify", "answer"]);
}
