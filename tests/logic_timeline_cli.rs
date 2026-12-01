mod common;
use serde_json::Value;
use std::fs;
#[test]
fn creates_edits_and_renders_chronological_timeline() {
    let home = common::home("logic-timeline", "main");
    let h = home.to_str().unwrap();
    for a in [
        vec!["timeline", "create", "roadmap", "--title", "ロードマップ"],
        vec![
            "timeline",
            "event-add",
            "roadmap",
            "--id",
            "b",
            "--date",
            "2026-02-01",
            "--label=公開",
        ],
        vec![
            "timeline",
            "event-add",
            "roadmap",
            "--id",
            "a",
            "--date",
            "2026-01-01",
            "--label=設計",
        ],
    ] {
        let (c, _, e) = common::run("diagram", &a, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((c, e.as_str()), (0, ""));
    }
    let p = home.join("plugin-data/foundation/diagrams/roadmap.json");
    let d: Value = serde_json::from_slice(&fs::read(p).unwrap()).unwrap();
    assert_eq!(d["type"], "timeline");
    assert_eq!(d["body"]["events"][0]["id"], "a");
    let (c, out, e) = common::run(
        "diagram",
        &["timeline", "render", "roadmap", "--width", "28"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((c, e.as_str()), (0, ""));
    assert!(out.contains("ロードマップ") && out.contains("設計") && out.contains("公開"));
    assert!(out.find("設計").unwrap() < out.find("公開").unwrap());
    assert!(out
        .lines()
        .all(|line| unicode_width::UnicodeWidthStr::width(line) <= 28));
}
#[test]
fn rejects_timeline_bad_text_and_preserves_file() {
    let home = common::home("logic-timeline", "invalid");
    let h = home.to_str().unwrap();
    let (c, _, _) = common::run(
        "diagram",
        &["timeline", "create", "bad", "--title", "計画"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(c, 0);
    let p = home.join("plugin-data/foundation/diagrams/bad.json");
    let before = fs::read(&p).unwrap();
    let (c, _, e) = common::run(
        "diagram",
        &[
            "timeline",
            "event-add",
            "bad",
            "--id",
            "x",
            "--date",
            "2026-01-01",
            "--label=✔",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(c, 1);
    assert!(e.contains("invalid label"));
    assert_eq!(fs::read(p).unwrap(), before);
}

#[test]
fn event_set_and_remove_update_only_selected_timeline_item() {
    let home = common::home("logic-timeline", "partial");
    let h = home.to_str().unwrap();
    let create = ["timeline", "create", "plan", "--title", "計画"];
    assert_eq!(
        common::run("diagram", &create, "", &[("HERMES_HOME", h)], &home).0,
        0
    );
    let first = [
        "timeline",
        "event-add",
        "plan",
        "--id",
        "first",
        "--date",
        "2026-02-01",
        "--label=公開",
    ];
    let second = [
        "timeline",
        "event-add",
        "plan",
        "--id",
        "second",
        "--date",
        "2026-01-01",
        "--label=設計",
    ];
    assert_eq!(
        common::run("diagram", &first, "", &[("HERMES_HOME", h)], &home).0,
        0
    );
    assert_eq!(
        common::run("diagram", &second, "", &[("HERMES_HOME", h)], &home).0,
        0
    );
    let update = [
        "timeline",
        "event-set",
        "plan",
        "--id",
        "first",
        "--date",
        "2025-12-01",
        "--label=準備",
    ];
    assert_eq!(
        common::run("diagram", &update, "", &[("HERMES_HOME", h)], &home).0,
        0
    );
    let path = home.join("plugin-data/foundation/diagrams/plan.json");
    let doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(doc["body"]["events"][0]["id"], "first");
    assert_eq!(doc["body"]["events"][0]["label"], "準備");
    let remove = ["timeline", "event-remove", "plan", "second"];
    assert_eq!(
        common::run("diagram", &remove, "", &[("HERMES_HOME", h)], &home).0,
        0
    );
    let doc: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(doc["body"]["events"].as_array().unwrap().len(), 1);
}
