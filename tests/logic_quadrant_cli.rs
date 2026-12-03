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
    assert!(out.contains("┼") && out.contains("│"));
    assert!(out.contains("0 [改訂案] (50, 70)"));
    assert!(out.contains("緊急度"));
}

#[test]
fn plots_distinct_quadrants_and_marks_collisions_with_display_width_aware_labels() {
    let home = common::home("logic-quadrant", "plot");
    let h = home.to_str().unwrap();
    for args in [
        vec![
            "quadrant",
            "create",
            "q",
            "--title",
            "優先度",
            "--x-label",
            "効果",
            "--y-label",
            "重要度",
        ],
        vec![
            "quadrant",
            "add",
            "q",
            "--id",
            "ne",
            "--label",
            "北東案",
            "--x",
            "50",
            "--y",
            "50",
        ],
        vec![
            "quadrant",
            "add",
            "q",
            "--id",
            "nw",
            "--label",
            "北西案",
            "--x",
            "-50",
            "--y",
            "50",
        ],
        vec![
            "quadrant",
            "add",
            "q",
            "--id",
            "sw",
            "--label",
            "南西案",
            "--x",
            "-50",
            "--y",
            "-50",
        ],
        vec![
            "quadrant",
            "add",
            "q",
            "--id",
            "se",
            "--label",
            "南東案",
            "--x",
            "50",
            "--y",
            "-50",
        ],
        vec![
            "quadrant",
            "add",
            "q",
            "--id",
            "same",
            "--label",
            "衝突する非常に長い日本語のラベルを幅でクリップするための点",
            "--x",
            "50",
            "--y",
            "-50",
        ],
    ] {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((code, err.as_str()), (0, ""));
    }
    let (code, out, err) = common::run(
        "diagram",
        &["quadrant", "render", "q", "--width", "48"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let plot: Vec<_> = out.lines().filter(|line| line.contains('│')).collect();
    assert!(plot[3].contains('0') && plot[3].contains('1'));
    assert!(plot[8].contains('2') && plot[8].contains('*'));
    assert!(out.contains("┼") && out.contains("注: 同じセルの点は *"));
    for label in ["北東案", "北西案", "南西案", "南東案"] {
        assert!(out.contains(label));
    }
    assert!(out.contains("[衝突する非常に長い日本語のラ…]"));
    assert!(out.contains("注: ラベルを表示幅に合わせて省略した。"));
    assert!(out.contains("(x, y)"));
    assert!(
        out.lines()
            .all(|line| unicode_width::UnicodeWidthStr::width(line) <= 48),
        "{}",
        out.lines()
            .map(|line| format!("{} {}", unicode_width::UnicodeWidthStr::width(line), line))
            .collect::<Vec<_>>()
            .join("\\n")
    );
}
#[test]
fn marks_points_after_the_36th_with_asterisk_instead_of_reusing_markers() {
    let home = common::home("logic-quadrant", "markers-overflow");
    let h = home.to_str().unwrap();
    let path = home.join("plugin-data/foundation/diagrams/q.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut document = serde_json::json!({
        "version": 1,
        "type": "quadrant",
        "title": "Markers",
        "body": { "x_label": "X", "y_label": "Y", "points": [] }
    });
    for index in 0..37 {
        document["body"]["points"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "id": format!("point-{index}"),
                "label": format!("point-{index}"),
                "x": ((index % 21) * 10) - 100,
                "y": if index < 21 { -100 } else { -80 },
            }));
    }
    fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();

    let (code, out, err) = common::run(
        "diagram",
        &["quadrant", "render", "q", "--width", "80"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.lines().any(|line| line == "z [point-35] (40, -80)"));
    assert!(out.lines().any(|line| line == "* [point-36] (50, -80)"));
    assert!(out.contains("注: 37件目以降のプロット記号は * で表示した。"));
}

#[test]
fn keeps_narrow_quadrant_legend_and_title_within_display_width() {
    let home = common::home("logic-quadrant", "width-12");
    let h = home.to_str().unwrap();
    let title = "優先順位を決定するための長いタイトル";
    let (code, _, err) = common::run(
        "diagram",
        &[
            "quadrant",
            "create",
            "q",
            "--title",
            title,
            "--x-label",
            "効果",
            "--y-label",
            "重要度",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let (code, _, err) = common::run(
        "diagram",
        &[
            "quadrant",
            "add",
            "q",
            "--id",
            "p",
            "--label",
            "重要な候補",
            "--x",
            "-100",
            "--y",
            "100",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));

    let (code, output, err) = common::run(
        "diagram",
        &["quadrant", "render", "q", "--width", "12"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(output.contains("凡例: 記号"));
    assert!(output.contains("ラベル・座標"));
    assert!(output.contains("0 [重要な"));
    assert!(output.contains(" (-100,100)"));
    assert!(output
        .lines()
        .all(|line| unicode_width::UnicodeWidthStr::width(line) <= 12));
    assert!(output.lines().next().unwrap().starts_with("優先順位"));
}

#[test]
fn renders_emoji_width_and_truncates_only_at_grapheme_boundaries() {
    let home = common::home("logic-quadrant", "grapheme-width");
    let h = home.to_str().unwrap();
    let family = "👨‍👩‍👧‍👦";
    let fitting_label = family.repeat(4);
    let clipped_label = format!("{}e\u{301}XYZ", family.repeat(14));
    for args in [
        vec![
            "quadrant",
            "create",
            "q",
            "--title",
            "Emoji",
            "--x-label",
            "X",
            "--y-label",
            "Y",
        ],
        vec![
            "quadrant",
            "add",
            "q",
            "--id",
            "fits",
            "--label",
            fitting_label.as_str(),
            "--x",
            "-50",
            "--y",
            "50",
        ],
        vec![
            "quadrant",
            "add",
            "q",
            "--id",
            "clips",
            "--label",
            clipped_label.as_str(),
            "--x",
            "50",
            "--y",
            "-50",
        ],
    ] {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((code, err.as_str()), (0, ""));
    }

    let (code, output, err) = common::run(
        "diagram",
        &["quadrant", "render", "q", "--width", "48"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(output.contains(&format!("[{}]", fitting_label)));
    assert!(output.contains(&format!("[{}e\u{301}…]", family.repeat(14))));
    assert!(output.contains("注: ラベルを表示幅に合わせて省略した。"));
    assert!(output
        .lines()
        .all(|line| unicode_width::UnicodeWidthStr::width(line) <= 48));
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
