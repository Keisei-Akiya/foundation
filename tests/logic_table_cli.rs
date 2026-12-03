mod common;

use serde_json::Value;
use std::fs;

#[test]
fn creates_table_edits_columns_and_rows_and_renders_japanese_aligned() {
    let home = common::home("logic-table", "partial-edit");
    let h = home.to_str().unwrap();
    let commands = [
        vec![
            "table",
            "create",
            "options",
            "--title",
            "比較",
            "--column-id",
            "name",
            "--column-label",
            "案",
        ],
        vec![
            "table",
            "column-add",
            "options",
            "--id",
            "cost",
            "--label",
            "費用",
        ],
        vec![
            "table",
            "row-add",
            "options",
            "--id",
            "a",
            "--label",
            "案A",
            "--cell",
            "name=低",
            "--cell",
            "cost=100円",
        ],
        vec![
            "table",
            "row-add",
            "options",
            "--id",
            "b",
            "--label",
            "案B",
            "--cell",
            "name=高",
            "--cell",
            "cost=日本語二百円",
        ],
    ];
    commands.into_iter().for_each(|args| {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((code, err.as_str()), (0, ""));
    });

    let path = home.join("plugin-data/foundation/diagrams/options.json");
    let document: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(document["type"], "table");
    assert_eq!(document["body"]["columns"].as_array().unwrap().len(), 2);
    assert_eq!(document["body"]["rows"].as_array().unwrap().len(), 2);

    let (code, output, err) = common::run(
        "diagram",
        &["table", "render", "options", "--width", "40"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(output.contains("比較"));
    assert!(output.contains("日本語二百円"));
    let lines: Vec<_> = output.lines().collect();
    let data_lines: Vec<_> = lines.iter().filter(|line| line.starts_with('|')).collect();
    assert!(data_lines.len() >= 3);
    assert!(data_lines.windows(2).all(|pair| {
        unicode_width::UnicodeWidthStr::width(*pair[0])
            == unicode_width::UnicodeWidthStr::width(*pair[1])
    }));
}

#[test]
fn rejects_table_rows_with_a_cell_count_mismatch_without_overwriting() {
    let home = common::home("logic-table", "invalid-row");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "table",
            "create",
            "bad",
            "--title",
            "比較",
            "--column-id",
            "a",
            "--column-label",
            "A",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let path = home.join("plugin-data/foundation/diagrams/bad.json");
    let before = fs::read(&path).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "table",
            "row-add",
            "bad",
            "--id",
            "r",
            "--label",
            "行",
            "--cell",
            "a=値",
            "--cell",
            "extra=余分",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("cell count does not match column count"));
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn render_reports_omitted_columns_when_width_is_insufficient() {
    let home = common::home("logic-table", "narrow");
    let h = home.to_str().unwrap();
    [
        vec![
            "table",
            "create",
            "narrow",
            "--title",
            "比較",
            "--column-id",
            "a",
            "--column-label",
            "A",
        ],
        vec!["table", "column-add", "narrow", "--id", "b", "--label", "B"],
        vec!["table", "column-add", "narrow", "--id", "c", "--label", "C"],
        vec![
            "table", "row-add", "narrow", "--id", "r", "--label", "案", "--cell", "a=一", "--cell",
            "b=二", "--cell", "c=三",
        ],
    ]
    .into_iter()
    .for_each(|args| {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((code, err.as_str()), (0, ""));
    });
    let (code, output, err) = common::run(
        "diagram",
        &["table", "render", "narrow", "--width", "12"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(output.contains("省略"));
}

#[test]
fn clips_long_title_to_requested_display_width() {
    let home = common::home("logic-table", "long-title");
    let h = home.to_str().unwrap();
    let title = "比較検討用の長いタイトルです".repeat(10);
    let (code, _, err) = common::run(
        "diagram",
        &[
            "table",
            "create",
            "long",
            "--title",
            &title,
            "--column-id",
            "a",
            "--column-label",
            "A",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));

    let (code, output, err) = common::run(
        "diagram",
        &["table", "render", "long", "--width", "20"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let rendered_title = output.lines().next().unwrap();
    assert!(rendered_title.ends_with('…'));
    assert!(rendered_title.starts_with("比較検討用"));
    assert!(unicode_width::UnicodeWidthStr::width(rendered_title) <= 20);
    assert!(output
        .lines()
        .all(|line| unicode_width::UnicodeWidthStr::width(line) <= 20));
}
