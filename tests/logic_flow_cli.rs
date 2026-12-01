mod common;

use serde_json::Value;
use std::fs;
use unicode_width::UnicodeWidthStr;

fn run(home: &std::path::Path, args: &[&str]) -> (i32, String, String) {
    common::run(
        "diagram",
        args,
        "",
        &[("HERMES_HOME", home.to_str().unwrap())],
        home,
    )
}

#[test]
fn creates_and_partially_edits_a_branching_flow_in_topological_order() {
    let home = common::home("logic-flow", "branching");
    let commands: &[&[&str]] = &[
        &[
            "flow",
            "create",
            "steps",
            "--title",
            "手順",
            "--node-id",
            "start",
            "--node-label",
            "申請する",
        ],
        &[
            "flow",
            "node-add",
            "steps",
            "--id",
            "approved",
            "--label",
            "承認された場合に次へ進む",
        ],
        &[
            "flow",
            "node-add",
            "steps",
            "--id",
            "rejected",
            "--label",
            "差し戻す",
        ],
        &[
            "flow",
            "node-add",
            "steps",
            "--id",
            "review",
            "--label",
            "内容を確認する",
        ],
        &[
            "flow", "edge-add", "steps", "--from", "start", "--to", "review",
        ],
        &[
            "flow",
            "edge-add",
            "steps",
            "--from",
            "review",
            "--to",
            "approved",
            "--label=承認",
        ],
        &[
            "flow",
            "edge-add",
            "steps",
            "--from",
            "review",
            "--to",
            "rejected",
            "--label=要修正",
        ],
    ];
    commands
        .iter()
        .for_each(|args| assert_eq!(run(&home, args).0, 0));

    let file = home.join("plugin-data/foundation/diagrams/steps.json");
    let document: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(document["type"], "flow");
    assert_eq!(document["body"]["nodes"].as_array().unwrap().len(), 4);
    assert_eq!(document["body"]["edges"].as_array().unwrap().len(), 3);
    let (code, output, error) = run(&home, &["flow", "render", "steps", "--width", "32"]);
    assert_eq!((code, error.as_str()), (0, ""));
    assert!(output.find("[start]").unwrap() < output.find("[review]").unwrap());
    assert!(output.find("[review]").unwrap() < output.find("[approved]").unwrap());
    assert!(output.contains("[rejected]"));
    assert!(output.contains("承認") && output.contains("要修正"));
    assert!(!output.contains(['✔', '⚠']));
    assert!(output
        .lines()
        .all(|line| UnicodeWidthStr::width(line) <= 32));
}

#[test]
fn edits_and_removes_nodes_and_edges_and_wraps_long_japanese_text() {
    let home = common::home("logic-flow", "partial");
    [
        &[
            "flow",
            "create",
            "partial",
            "--title",
            "長い手順の見出しを表示する",
            "--node-id",
            "a",
            "--node-label",
            "開始する",
        ][..],
        &[
            "flow",
            "node-add",
            "partial",
            "--id",
            "b",
            "--label",
            "確認する",
        ],
        &["flow", "edge-add", "partial", "--from", "a", "--to", "b"],
        &[
            "flow",
            "node-set",
            "partial",
            "--id",
            "b",
            "--label",
            "承認または修正を判断する",
        ],
    ]
    .iter()
    .for_each(|args| assert_eq!(run(&home, args).0, 0));

    let (code, output, error) = run(&home, &["flow", "render", "partial", "--width", "16"]);
    assert_eq!((code, error.as_str()), (0, ""));
    assert!(output.contains("[折り返しあり]"));
    assert!(output
        .lines()
        .all(|line| UnicodeWidthStr::width(line) <= 16));

    assert_eq!(
        run(
            &home,
            &["flow", "edge-remove", "partial", "--from", "a", "--to", "b"]
        )
        .0,
        0
    );
    assert_eq!(run(&home, &["flow", "node-remove", "partial", "a"]).0, 0);
    let document: Value = serde_json::from_slice(
        &fs::read(home.join("plugin-data/foundation/diagrams/partial.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(document["body"]["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(document["body"]["edges"].as_array().unwrap().len(), 0);
    assert_eq!(
        document["body"]["nodes"][0]["label"],
        "承認または修正を判断する"
    );
}

#[test]
fn rejects_cycles_and_keeps_the_previous_diagram_unchanged() {
    let home = common::home("logic-flow", "cycle");
    [
        &[
            "flow",
            "create",
            "cycle",
            "--title",
            "循環",
            "--node-id",
            "a",
            "--node-label",
            "開始",
        ][..],
        &["flow", "node-add", "cycle", "--id", "b", "--label", "終了"],
        &["flow", "edge-add", "cycle", "--from", "a", "--to", "b"],
    ]
    .iter()
    .for_each(|args| assert_eq!(run(&home, args).0, 0));
    let file = home.join("plugin-data/foundation/diagrams/cycle.json");
    let before = fs::read(&file).unwrap();
    let (code, _, error) = run(
        &home,
        &["flow", "edge-add", "cycle", "--from", "b", "--to", "a"],
    );
    assert_eq!(code, 1);
    assert!(error.contains("cycle detected"));
    assert_eq!(fs::read(file).unwrap(), before);
}

#[test]
fn rejects_invalid_invocation_and_preserves_existing_table_dispatch() {
    let home = common::home("logic-flow", "compatibility");
    let (code, _, error) = run(&home, &["flow", "create"]);
    assert_eq!(code, 2);
    assert!(error.contains("usage:"));
    let (code, _, error) = run(
        &home,
        &[
            "table",
            "create",
            "matrix",
            "--title",
            "比較",
            "--column-id",
            "option",
            "--column-label",
            "案",
        ],
    );
    assert_eq!((code, error.as_str()), (0, ""));
    assert!(home
        .join("plugin-data/foundation/diagrams/matrix.json")
        .is_file());
}
