mod common;
use serde_json::Value;
use std::fs;
#[test]
fn creates_edits_and_renders_quadrant_points_with_japanese_labels() {
    let home = common::home("logic-quadrant", "render");
    let h = home.to_str().unwrap();
    let cmds = [
        vec![
            "quadrant",
            "create",
            "priority",
            "--title",
            "優先度",
            "--x-label",
            "緊急度",
            "--y-label",
            "重要度",
        ],
        vec![
            "quadrant",
            "add",
            "priority",
            "--id",
            "a",
            "--label",
            "対応案",
            "--x",
            "60",
            "--y",
            "80",
        ],
        vec![
            "quadrant",
            "set",
            "priority",
            "--id",
            "a",
            "--label",
            "改訂案",
            "--x",
            "50",
            "--y",
            "70",
        ],
    ];
    for args in cmds {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((code, err.as_str()), (0, ""));
    }
    let path = home.join("plugin-data/foundation/diagrams/priority.json");
    let doc: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(doc["type"], "quadrant");
    assert_eq!(doc["body"]["points"][0]["x"], 50);
    let (code, out, err) = common::run(
        "diagram",
        &["quadrant", "render", "priority", "--width", "48"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("優先度") && out.contains("緊急度") && out.contains("改訂案"));
}
#[test]
fn rejects_bad_coordinates_without_overwriting_and_reports_narrow_width() {
    let home = common::home("logic-quadrant", "reject");
    let h = home.to_str().unwrap();
    common::run(
        "diagram",
        &[
            "quadrant",
            "create",
            "q",
            "--title",
            "地図",
            "--x-label",
            "横",
            "--y-label",
            "縦",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    let path = home.join("plugin-data/foundation/diagrams/q.json");
    let before = fs::read(&path).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "quadrant", "add", "q", "--id", "bad", "--label", "不正", "--x", "101", "--y", "0",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("coordinate"));
    assert_eq!(fs::read(&path).unwrap(), before);
    let (code, _, _) = common::run(
        "diagram",
        &["quadrant", "render", "q", "--width", "8"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 2);
}
