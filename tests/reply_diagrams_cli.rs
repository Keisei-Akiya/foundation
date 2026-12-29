mod common;

use serde_json::{json, Value};
use std::fs;

fn transform(name: &str, text: &str) -> Value {
    let home = common::home("reply-diagrams", name);
    fs::create_dir_all(home.join("plugin-data")).unwrap();
    let (code, stdout, stderr) = common::run(
        "reply-diagrams",
        &[],
        &json!({ "response_text": text }).to_string(),
        &[("HERMES_HOME", home.to_str().unwrap())],
        &home,
    );
    assert_eq!(code, 0, "{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

fn previews(value: &Value) -> Vec<String> {
    value["text"]
        .as_str()
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("::preview{file=\"")?.strip_suffix("\"}"))
        .map(|path| fs::read_to_string(path).unwrap())
        .collect()
}

#[test]
fn replaces_tree_and_flow_blocks_and_keeps_the_prose() {
    let output = transform(
        "blocks",
        "結論。\n\n```tree\n- 根\n  - 枝<a>\n```\n\n```flow\n開始 -> 判定\n判定 -> 終了 : はい\n判定 -> 開始 : いいえ\n```\n後書き。",
    );
    let text = output["text"].as_str().unwrap();
    assert!(text.starts_with("結論。\n\n::preview"));
    assert!(text.ends_with("\n後書き。"));
    let html = previews(&output);
    assert_eq!(html.len(), 2);
    assert!(html[0].contains("枝&lt;a&gt;"));
    assert_eq!(html[1].matches("<rect ").count(), 3);
    assert_eq!(html[1].matches("class=\"l\"").count(), 3);
    assert!(html[1].contains(">はい</text>"));
}

#[test]
fn draws_a_tree_whose_root_has_no_bullet() {
    let output = transform("bare-root", "```tree\n根の名前\n  - 子\n    - 孫\n```");
    let html = previews(&output);
    assert_eq!(html.len(), 1);
    assert!(html[0].contains("根の名前"));
    assert_eq!(html[0].matches("<li>").count(), 3);
}

#[test]
fn draws_every_root_of_a_multi_tree_block() {
    for (name, body) in [
        ("bare", "甲\n  - 子\n乙\n  - 丙"),
        ("bullet", "- 甲\n  - 子\n- 乙\n  - 丙"),
    ] {
        let html = previews(&transform(name, &format!("```tree\n{body}\n```")));
        assert_eq!(html.len(), 1, "{name}");
        assert_eq!(html[0].matches("<li>").count(), 4, "{name}");
        assert!(html[0].contains(">甲</span><ul>"), "{name}");
        assert!(html[0].contains(">乙</span><ul>"), "{name}");
    }
}

#[test]
fn leaves_replies_it_cannot_draw() {
    for (name, text) in [
        ("plain", "図は無い。"),
        ("directory", "```tree\nsrc\n└─ main.rs\n```"),
        ("bare-sibling-roots", "```tree\na\n- b\n```"),
        ("bare-line", "```tree\nsrc\n```"),
        ("no-arrow", "```flow\nただの文\n```"),
        ("unclosed", "```flow\na -> b"),
        ("other-language", "```bash\na -> b\n```"),
    ] {
        assert_eq!(transform(name, text), json!({}), "{name}");
    }
}
