mod common;
use serde_json::Value;
use std::fs;

#[test]
fn numeric_cli_create_edit_validate_and_render() {
    let home = common::home("numeric", "cli");
    let h = home.to_str().unwrap();
    let invoke = |args: &[&str]| common::run("diagram", args, "", &[("HERMES_HOME", h)], &home);
    for args in [
        vec![
            "numeric", "create", "revenue", "--kind", "bar", "--title", "売上", "--min", "-10",
            "--max", "10", "--unit", "万円",
        ],
        vec![
            "numeric",
            "add",
            "revenue",
            "--point-id",
            "east",
            "--label",
            "東日本",
            "--value",
            "-5",
        ],
        vec![
            "numeric",
            "add",
            "revenue",
            "--point-id",
            "west",
            "--label",
            "西日本",
            "--value",
            "0",
        ],
        vec![
            "numeric",
            "set",
            "revenue",
            "--point-id",
            "east",
            "--label",
            "東日本改",
            "--value",
            "5",
        ],
    ] {
        let (code, _, err) = invoke(&args);
        assert_eq!((code, err.as_str()), (0, ""), "{args:?}");
    }
    let path = home.join("plugin-data/foundation/diagrams/revenue.json");
    let doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(doc["type"], "numeric");
    assert_eq!(doc["body"]["points"][0]["id"], "east");
    assert_eq!(doc["body"]["points"][0]["value"], 5.0);
    assert_eq!(doc["body"]["points"][1]["value"], 0.0);
    let (code, out, err) = invoke(&["numeric", "render", "revenue", "--width", "18"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.contains("売上")
            && out.contains("東日本改")
            && out.contains("西日本")
            && out.contains("0万円")
    );
    for args in [
        vec![
            "numeric",
            "add",
            "revenue",
            "--point-id",
            "bad",
            "--label",
            "不正",
            "--value",
            "NaN",
        ],
        vec![
            "numeric",
            "add",
            "revenue",
            "--point-id",
            "bad",
            "--label",
            "範囲外",
            "--value",
            "11",
        ],
    ] {
        let (code, _, _) = invoke(&args);
        assert_eq!(code, 1);
        let after: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(after, doc);
    }
}

#[test]
fn numeric_cli_supports_trend_order_and_rejects_narrow_width() {
    let home = common::home("numeric", "trend");
    let h = home.to_str().unwrap();
    let invoke = |args: &[&str]| common::run("diagram", args, "", &[("HERMES_HOME", h)], &home);
    assert_eq!(
        invoke(&[
            "numeric", "create", "trend", "--kind", "trend", "--title", "推移", "--min", "0",
            "--max", "100", "--unit", "%"
        ])
        .0,
        0
    );
    for (id, value) in [("first", "80"), ("next", "20")] {
        assert_eq!(
            invoke(&[
                "numeric",
                "add",
                "trend",
                "--point-id",
                id,
                "--label",
                id,
                "--value",
                value
            ])
            .0,
            0
        );
    }
    let (code, out, _) = invoke(&["numeric", "render", "trend"]);
    assert_eq!(code, 0);
    assert!(out.find("first:").unwrap() < out.find("next:").unwrap());
    assert_eq!(invoke(&["numeric", "render", "trend", "--width", "8"]).0, 2);
}
