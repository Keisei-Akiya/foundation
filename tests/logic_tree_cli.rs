mod common;

#[test]
fn prune_is_disabled_and_retains_all_data_even_for_old_answered_pairs() {
    let home = common::home("diagram-management", "prune-disabled");
    let dir = home.join(".hermes/plugin-data/foundation/diagrams");
    std::fs::create_dir_all(&dir).unwrap();
    let fixtures = [
        (
            "old-tree.json",
            r#"{"version":1,"type":"tree","title":"t","body":{"nodes":[{"id":"n","label":"node","parent":null}]}}"#,
        ),
        (
            "old-tree.review.json",
            r#"{"version":1,"marks":{"n":"agree"}}"#,
        ),
        (
            "old-checklist.json",
            r#"{"version":1,"type":"checklist","title":"t","body":{"items":[{"id":"i","label":"item"}]}}"#,
        ),
        (
            "old-checklist.checklist.json",
            r#"{"version":1,"checks":{"i":true}}"#,
        ),
        (
            "same-ids.json",
            r#"{"version":1,"type":"tree","title":"new revision","body":{"nodes":[{"id":"n","label":"changed node","parent":null}]}}"#,
        ),
        (
            "same-ids.review.json",
            r#"{"version":1,"marks":{"n":"agree"}}"#,
        ),
    ];
    for (name, contents) in fixtures {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    std::fs::write(dir.join(".old-tree.write.lock"), "writer active").unwrap();

    let (code, out, err) = common::run(
        "diagram",
        &["manage", "prune", "--older-than-days", "30"],
        "",
        &[("HERMES_HOME", home.join(".hermes").to_str().unwrap())],
        &home,
    );
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert!(err.contains("pruning is disabled"), "{err}");
    assert!(err.contains("safe deletion cannot be guaranteed"), "{err}");
    for (name, contents) in fixtures {
        assert_eq!(std::fs::read_to_string(dir.join(name)).unwrap(), contents);
    }
    assert_eq!(
        std::fs::read_to_string(dir.join(".old-tree.write.lock")).unwrap(),
        "writer active"
    );
}

#[cfg(unix)]
#[test]
fn management_refuses_symlinked_storage_ancestors() {
    let home = common::home("diagram-management", "storage-symlink");
    let hermes = home.join(".hermes");
    std::fs::create_dir_all(&hermes).unwrap();
    let outside = home.join("outside");
    let diagrams = outside.join("foundation/diagrams");
    std::fs::create_dir_all(&diagrams).unwrap();
    std::fs::write(
        diagrams.join("old.json"),
        r#"{"version":1,"type":"tree","title":"t","body":{"nodes":[{"id":"n","label":"node","parent":null}]}}"#,
    )
    .unwrap();
    std::fs::write(
        diagrams.join("old.review.json"),
        r#"{"version":1,"marks":{"n":"agree"}}"#,
    )
    .unwrap();
    std::process::Command::new("touch")
        .args(["-t", "200001010000"])
        .arg(diagrams.join("old.review.json"))
        .status()
        .unwrap();
    std::os::unix::fs::symlink(&outside, hermes.join("plugin-data")).unwrap();

    let (code, _, err) = common::run(
        "diagram",
        &["manage", "prune", "--older-than-days", "30"],
        "",
        &[("HERMES_HOME", hermes.to_str().unwrap())],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("pruning is disabled"));
    assert!(diagrams.join("old.json").exists());
    assert!(diagrams.join("old.review.json").exists());
}

#[test]
fn prune_requires_an_explicit_positive_age() {
    let home = common::home("diagram-management", "prune-args");
    let (code, _, err) = common::run("diagram", &["manage", "prune"], "", &[], &home);
    assert_eq!(code, 2);
    assert!(err.contains("usage"));
    let (code, _, err) = common::run(
        "diagram",
        &["manage", "prune", "--older-than-days", "0"],
        "",
        &[],
        &home,
    );
    assert_eq!(code, 2);
    assert!(err.contains("positive integer"));
}

#[test]
fn management_lists_unanswered_and_answers_conservatively() {
    let home = common::home("diagram-management", "list");
    let dir = home.join(".hermes/plugin-data/foundation/diagrams");
    std::fs::create_dir_all(&dir).unwrap();
    let fixtures = [
        (
            "answered",
            r#"{"version":1,"type":"tree","title":"t","body":{"nodes":[{"id":"n","label":"node","parent":null}]}}"#,
        ),
        (
            "extra-result-fields",
            r#"{"version":1,"type":"tree","title":"t","body":{"nodes":[{"id":"n","label":"node","parent":null}]}}"#,
        ),
        (
            "partial",
            r#"{"version":1,"type":"tree","title":"t","body":{"nodes":[{"id":"n","label":"node","parent":null},{"id":"m","label":"other","parent":"n"}]}}"#,
        ),
        (
            "open",
            r#"{"version":1,"type":"checklist","title":"t","body":{"items":[]}}"#,
        ),
        (
            "form",
            r#"{"version":1,"type":"form","title":"t","body":{}}"#,
        ),
        (
            "form-empty",
            r#"{"version":1,"type":"form","title":"t","body":{"items":[]}}"#,
        ),
    ];
    for (id, json) in fixtures {
        std::fs::write(dir.join(format!("{id}.json")), json).unwrap();
    }
    std::fs::write(
        dir.join("answered.review.json"),
        r#"{"version":1,"marks":{"n":"agree"}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("extra-result-fields.review.json"),
        r#"{"version":1,"marks":{"n":"agree"},"source":"external"}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("partial.review.json"),
        r#"{"version":1,"marks":{"n":"agree"}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("form.result.json"),
        r#"{"version":1,"answers":{"x":"ok"}}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("form-empty.result.json"),
        r#"{"version":1,"answers":{}}"#,
    )
    .unwrap();
    std::fs::write(dir.join("broken.json"), "{").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("answered.json", dir.join("link.json")).unwrap();
    let (code, out, err) = common::run("diagram", &["manage", "list"], "", &[], &home);
    assert_eq!((code, err.as_str()), (0, ""));
    let rows: serde_json::Value = serde_json::from_str(&out).unwrap();
    let statuses: std::collections::BTreeMap<_, _> = rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["id"].as_str().unwrap(), row["status"].as_str().unwrap()))
        .collect();
    assert_eq!(statuses.get("answered"), Some(&"answered"));
    assert_eq!(statuses.get("extra-result-fields"), Some(&"unanswered"));
    assert_eq!(statuses.get("open"), Some(&"unanswered"));
    assert_eq!(statuses.get("form"), Some(&"unknown"));
    assert_eq!(statuses.get("form-empty"), Some(&"unanswered"));
    assert_eq!(statuses.get("broken"), Some(&"unknown"));
    #[cfg(unix)]
    assert_eq!(statuses.get("link"), Some(&"unknown"));

    let (code, out, err) = common::run("diagram", &[], "", &[], &home);
    assert_eq!((code, err.as_str()), (0, ""));
    let unanswered: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        unanswered
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["extra-result-fields", "form-empty", "open", "partial"]
    );
}

use serde_json::Value;
use std::fs;

#[test]
fn creates_tree_adds_node_and_renders_japanese_with_wrapping_notice() {
    let home = common::home("logic-tree", "render");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "検討",
            "--root-id",
            "root",
            "--root-label",
            "結論",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "add",
            "demo",
            "--id",
            "reason",
            "--parent",
            "root",
            "--label",
            "これは幅を超えて折り返す日本語の理由",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "render", "demo", "--width", "20"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("折り返し"));
    assert!(out.contains("reason"));
    let file = home.join("plugin-data/foundation/diagrams/demo.json");
    let diagram: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    assert_eq!(diagram["version"], 1);
    assert_eq!(diagram["type"], "tree");
    assert_eq!(diagram["body"]["nodes"].as_array().unwrap().len(), 2);
}

#[test]
fn rejects_bad_tree_and_unsafe_identifier_without_writing() {
    let home = common::home("logic-tree", "reject");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "../escape",
            "--title",
            "x",
            "--root-id",
            "root",
            "--root-label",
            "x",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 2);
    assert!(err.contains("invalid diagram id"));
    assert!(!home.join("plugin-data/foundation/diagrams").exists());
}

#[test]
fn validation_reports_duplicate_and_missing_parent_ids() {
    let home = common::home("logic-tree", "validate");
    let h = home.to_str().unwrap();
    let (code, _, _) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "bad",
            "--title",
            "x",
            "--root-id",
            "root",
            "--root-label",
            "x",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 0);
    let path = home.join("plugin-data/foundation/diagrams/bad.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    doc["body"]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"id":"child","parent":"missing","label":"bad"}));
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &["tree", "render", "bad"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("parent does not exist"));
    doc["body"]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"id":"root","parent":null,"label":"duplicate"}));
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &["tree", "render", "bad"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("duplicate node id"));
    doc["body"]["nodes"] = serde_json::json!([{"id":"root","parent":null,"label":"x"}]);
    doc["type"] = Value::String("future".into());
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &["tree", "render", "bad"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("unknown diagram type"));
    doc["type"] = Value::String("tree".into());
    doc.as_object_mut().unwrap().remove("title");
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &["tree", "render", "bad"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("invalid diagram JSON"));
}

#[test]
fn rows_and_render_share_stable_branch_lines_and_fit_width() {
    let home = common::home("logic-tree", "formatted-rows");
    let h = home.to_str().unwrap();
    for args in [
        vec![
            "tree",
            "create",
            "demo",
            "--title",
            "非常に長いタイトルです。これはタイトルの折り返し確認です",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        vec![
            "tree",
            "add",
            "demo",
            "--id",
            "first",
            "--parent",
            "root",
            "--label",
            "First child",
        ],
        vec![
            "tree",
            "add",
            "demo",
            "--id",
            "leaf",
            "--parent",
            "first",
            "--label",
            "A long Japanese child label 日本語",
        ],
        vec![
            "tree", "add", "demo", "--id", "last", "--parent", "root", "--label", "Last",
        ],
    ] {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((code, err.as_str()), (0, ""));
    }
    let (code, rows_out, err) = common::run(
        "diagram",
        &["tree", "rows", "demo", "--width", "24"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let rows: Value = serde_json::from_str(&rows_out).unwrap();
    let rows = rows.as_array().unwrap();
    assert_eq!(rows[1]["depth"], 1);
    assert_eq!(rows[1]["parent"], "root");
    assert!(
        rows[1]["lines"].as_array().is_some(),
        "rows must expose formatted physical lines"
    );
    let (code, rendered, err) = common::run(
        "diagram",
        &["tree", "render", "demo", "--width", "24"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    for row in rows {
        for line in row["lines"].as_array().unwrap() {
            assert!(
                rendered.contains(line.as_str().unwrap()),
                "render omitted row line: {line}"
            );
        }
    }
    assert!(rows[1]["lines"][0].as_str().unwrap().contains("├──"));
    assert!(rows[3]["lines"][0].as_str().unwrap().contains("└──"));
    assert!(rendered.contains("折り返し"));
    assert!(rendered
        .lines()
        .all(|line| unicode_width::UnicodeWidthStr::width(line) <= 24));
    let (code, _, err) = common::run(
        "diagram",
        &["tree", "render", "demo", "--width", "8"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("width") && err.contains("increase"));
}

#[test]
fn render_sanitizes_controls_and_keeps_wide_graphemes_within_width() {
    let home = common::home("logic-tree", "unicode-layout");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "unicode",
            "--title",
            "Title\nnext",
            "--root-id",
            "root",
            "--root-label",
            "日本語 👨‍👩‍👧‍👦\u{1b}[31mred\u{1b}[0m",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let (code, rendered, err) = common::run(
        "diagram",
        &["tree", "render", "unicode", "--width", "28"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(!rendered.contains('\u{1b}'));
    assert!(rendered.contains("↵"));
    assert!(rendered.contains("👨‍👩‍👧‍👦"));
    assert!(rendered
        .lines()
        .all(|line| unicode_width::UnicodeWidthStr::width(line) <= 28));
}

#[test]
fn rows_are_fully_expanded_with_depth_and_parent_metadata() {
    let home = common::home("logic-tree", "rows");
    let h = home.to_str().unwrap();
    for args in [
        vec![
            "tree",
            "create",
            "demo",
            "--title",
            "T",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        vec![
            "tree", "add", "demo", "--id", "child", "--parent", "root", "--label", "Child",
        ],
        vec![
            "tree", "add", "demo", "--id", "leaf", "--parent", "child", "--label", "Leaf",
        ],
    ] {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((code, err.as_str()), (0, ""));
    }
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "rows", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let rows: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 3);
    assert_eq!(rows[0]["depth"], 0);
    assert!(rows[0]["parent"].is_null());
    assert_eq!(rows[1]["depth"], 1);
    assert_eq!(rows[1]["parent"], "root");
    assert_eq!(rows[2]["depth"], 2);
    assert_eq!(rows[2]["parent"], "child");
}

#[test]
fn rejects_node_and_depth_limits() {
    let home = common::home("logic-tree", "limits");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "T",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let path = home.join("plugin-data/foundation/diagrams/demo.json");
    let mut doc: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    doc["body"]["nodes"] = Value::Array(
        (0..1001)
            .map(|i| serde_json::json!({"id":format!("n{i}"),"parent":null,"label":"n"}))
            .collect(),
    );
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &["tree", "render", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("node limit exceeded"));
    doc["body"]["nodes"] = Value::Array(
        (0..66)
            .map(|i| serde_json::json!({
                "id":format!("n{i}"),
                "parent":if i == 0 { Value::Null } else { Value::String(format!("n{}", i - 1)) },
                "label":"n"
            }))
            .collect(),
    );
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &["tree", "render", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("depth limit exceeded"));
}

#[test]
fn rejects_cycles_without_corrupting_saved_tree() {
    let home = common::home("logic-tree", "cycle");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "T",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree", "add", "demo", "--id", "child", "--parent", "root", "--label", "Child",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree", "set", "demo", "--id", "root", "--parent", "child", "--label", "Root",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("cycle detected"));
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "rows", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("\"depth\":0"));
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_storage_ancestors_without_touching_outside_files() {
    use std::os::unix::fs::symlink;

    for component in ["plugin-data", "foundation"] {
        let home = common::home("logic-tree", component);
        let outside = common::home("logic-tree-outside", component);
        let external_home = outside;
        let outside_file = external_home.join("plugin-data/foundation/diagrams/demo.json");
        fs::create_dir_all(outside_file.parent().unwrap()).unwrap();
        let (code, _, err) = common::run(
            "diagram",
            &[
                "tree",
                "create",
                "demo",
                "--title",
                "T",
                "--root-id",
                "root",
                "--root-label",
                "Root",
            ],
            "",
            &[("HERMES_HOME", external_home.to_str().unwrap())],
            &external_home,
        );
        assert_eq!((code, err.as_str()), (0, ""));
        let original = fs::read(&outside_file).unwrap();
        if component == "plugin-data" {
            symlink(external_home.join("plugin-data"), home.join("plugin-data")).unwrap();
        } else {
            fs::create_dir_all(home.join("plugin-data")).unwrap();
            symlink(
                external_home.join("plugin-data/foundation"),
                home.join("plugin-data/foundation"),
            )
            .unwrap();
        }

        let (code, _, err) = common::run(
            "diagram",
            &[
                "tree", "add", "demo", "--id", "child", "--parent", "root", "--label", "Changed",
            ],
            "",
            &[("HERMES_HOME", home.to_str().unwrap())],
            &home,
        );
        assert_eq!(code, 1, "component {component}: {err}");
        assert!(err.contains("symlink"), "component {component}: {err}");
        assert_eq!(fs::read(&outside_file).unwrap(), original);
    }
}

#[cfg(unix)]
#[test]
fn creates_private_diagrams_directory_without_changing_shared_parent_modes() {
    use std::os::unix::fs::PermissionsExt;

    let home = common::home("logic-tree", "permissions");
    let shared = home.join("plugin-data/foundation");
    fs::create_dir_all(&shared).unwrap();
    fs::set_permissions(home.join("plugin-data"), fs::Permissions::from_mode(0o751)).unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o755)).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "T",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        "",
        &[("HERMES_HOME", home.to_str().unwrap())],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        fs::metadata(shared.join("diagrams"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(home.join("plugin-data"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o751
    );
    assert_eq!(
        fs::metadata(&shared).unwrap().permissions().mode() & 0o777,
        0o755
    );
}

#[test]
fn rendered_rows_never_emit_terminal_controls_from_title_or_labels() {
    let home = common::home("logic-tree", "terminal-controls");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "Title\u{85}\u{1b}[31m",
            "--root-id",
            "root",
            "--root-label",
            "Label",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "add",
            "demo",
            "--id",
            "child",
            "--parent",
            "root",
            "--label",
            "Label\u{1b}[2J",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    for args in [vec!["tree", "render", "demo"], vec!["tree", "rows", "demo"]] {
        let (code, out, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(
            !out.chars().any(|ch| ch.is_control() && ch != '\n'),
            "{out:?}"
        );
        assert!(
            !out.contains('\u{85}') && !out.contains('\u{9b}'),
            "{out:?}"
        );
    }
}

#[test]
fn rejects_width_ambiguous_symbols_in_title_id_label_and_rows() {
    let home = common::home("logic-tree", "ambiguous-glyphs");
    let h = home.to_str().unwrap();
    for (field, args) in [
        (
            "title",
            vec![
                "tree",
                "create",
                "demo",
                "--title",
                "bad ✔",
                "--root-id",
                "root",
                "--root-label",
                "Root",
            ],
        ),
        (
            "root id",
            vec![
                "tree",
                "create",
                "demo",
                "--title",
                "Title",
                "--root-id",
                "root⚠",
                "--root-label",
                "Root",
            ],
        ),
        (
            "label",
            vec![
                "tree",
                "create",
                "demo",
                "--title",
                "Title",
                "--root-id",
                "root",
                "--root-label",
                "bad ⚠",
            ],
        ),
    ] {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!(code, 1, "{field}: {err}");
        assert!(err.contains("✔") || err.contains("⚠"), "{field}: {err}");
        assert!(
            err.contains("ASCII") || err.contains("幅"),
            "{field}: {err}"
        );
    }
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "Title",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    for (node_id, label) in [("bad✔", "Label"), ("child", "bad ⚠")] {
        let (code, _, err) = common::run(
            "diagram",
            &[
                "tree", "add", "demo", "--id", node_id, "--parent", "root", "--label", label,
            ],
            "",
            &[("HERMES_HOME", h)],
            &home,
        );
        assert_eq!(code, 1, "{node_id}/{label}: {err}");
        assert!(err.contains("✔") || err.contains("⚠"), "{err}");
    }
    fs::write(
        home.join("plugin-data/foundation/diagrams/demo.json"),
        r#"{"version":1,"type":"tree","title":"Title","body":{"nodes":[{"id":"root","parent":null,"label":"Bad ⚠"}]}}"#,
    )
    .unwrap();
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "rows", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert!(err.contains("width-ambiguous symbol"));
    assert!(err.contains("✔") && err.contains("⚠"));
}

#[test]
fn rejects_control_characters_in_node_ids_and_parents_without_mutating_files() {
    let home = common::home("logic-tree", "unsafe-node-ids");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "bad",
            "--title",
            "Title",
            "--root-id",
            "x\u{85}",
            "--root-label",
            "Root",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_ne!(code, 0);
    assert!(err.contains("node id") && err.contains("control character"));
    assert!(!err.trim_end().chars().any(char::is_control));
    assert!(!home
        .join("plugin-data/foundation/diagrams/bad.json")
        .exists());

    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "Title",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let path = home.join("plugin-data/foundation/diagrams/demo.json");
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree", "add", "demo", "--id", "child", "--parent", "root", "--label", "Child",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let baseline = fs::read(&path).unwrap();
    let cases = [
        vec![
            "tree", "add", "demo", "--id", "x\u{85}", "--parent", "root", "--label", "Child",
        ],
        vec![
            "tree", "add", "demo", "--id", "child", "--parent", "x\u{9b}", "--label", "Child",
        ],
        vec![
            "tree", "set", "demo", "--id", "x\u{85}", "--parent", "root", "--label", "Child",
        ],
        vec![
            "tree", "set", "demo", "--id", "root", "--parent", "x\u{85}", "--label", "Root",
        ],
        vec!["tree", "remove", "demo", "x\u{9b}"],
    ];
    for args in cases {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_ne!(code, 0, "{args:?}");
        assert!(err.contains("control character"), "{err:?}");
        assert!(!err.trim_end().chars().any(char::is_control), "{err:?}");
        assert_eq!(fs::read(&path).unwrap(), baseline, "{args:?}");
    }

    let (code, out, err) = common::run(
        "diagram",
        &["tree", "rows", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let rows: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(rows[0]["id"], "root");
    assert_eq!(rows[0]["parent"], Value::Null);
    assert_eq!(rows[1]["id"], "child");
    assert_eq!(rows[1]["parent"], "root");

    let mut doc: Value = serde_json::from_slice(&baseline).unwrap();
    doc["body"]["nodes"] = serde_json::json!([
        {"id":"x\u{85}","parent":null,"label":"Root"},
        {"id":"x\u{9b}","parent":"x\u{85}","label":"Child"}
    ]);
    let invalid_id_bytes = serde_json::to_vec(&doc).unwrap();
    fs::write(&path, &invalid_id_bytes).unwrap();
    for args in [
        vec!["tree", "rows", "demo"],
        vec![
            "tree", "add", "demo", "--id", "next", "--parent", "x\u{85}", "--label", "Next",
        ],
    ] {
        let (code, _, err) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_ne!(code, 0);
        assert!(err.contains("control character"), "{err:?}");
        assert!(!err.trim_end().chars().any(char::is_control), "{err:?}");
        assert_eq!(fs::read(&path).unwrap(), invalid_id_bytes);
    }

    doc["body"]["nodes"] = serde_json::json!([
        {"id":"root","parent":null,"label":"Root"},
        {"id":"child","parent":"x\u{85}","label":"Child"}
    ]);
    let invalid_parent_bytes = serde_json::to_vec(&doc).unwrap();
    fs::write(&path, &invalid_parent_bytes).unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &["tree", "render", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_ne!(code, 0);
    assert!(
        err.contains("parent id") && err.contains("control character"),
        "{err:?}"
    );
    assert!(!err.trim_end().chars().any(char::is_control), "{err:?}");
    assert_eq!(fs::read(&path).unwrap(), invalid_parent_bytes);
}

#[test]
fn review_status_depends_only_on_result_while_review_read_requires_tree() {
    let home = common::home("logic-tree", "review-status-without-tree");
    let h = home.to_str().unwrap();
    let diagrams = home.join("plugin-data/foundation/diagrams");
    fs::create_dir_all(&diagrams).unwrap();
    let result = diagrams.join("orphan.review.json");
    let status = |home: &std::path::Path| {
        common::run(
            "diagram",
            &["tree", "review-status", "orphan"],
            "",
            &[("HERMES_HOME", home.to_str().unwrap())],
            home,
        )
    };
    let (code, out, err) = status(&home);
    assert_eq!((code, out.as_str(), err.as_str()), (3, "unanswered\n", ""));
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "review-read", "orphan"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert!(err.contains("read diagram"));

    fs::write(&result, br#"{"version":1,"marks":{"node":"agree"}}"#).unwrap();
    let (code, out, err) = status(&home);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "answered\n", ""));
    fs::write(&result, br#"{"version":2,"marks":{}}"#).unwrap();
    let (code, out, err) = status(&home);
    assert_eq!((code, out.as_str(), err.as_str()), (4, "corrupt\n", ""));
}

#[test]
fn review_status_and_read_report_unanswered_answered_and_stale_marks() {
    let home = common::home("logic-tree", "review-read");
    let h = home.to_str().unwrap();
    let tree = home.join("plugin-data/foundation/diagrams/demo.json");
    let result = home.join("plugin-data/foundation/diagrams/demo.review.json");
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "T",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "review-status", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, out.as_str(), err.as_str()), (3, "unanswered\n", ""));
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "review-read", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, out.as_str(), err.as_str()), (3, "", ""));

    fs::write(
        &result,
        r#"{"version":1,"marks":{"root":"agree","gone":"hold"}}"#,
    )
    .unwrap();
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "review-status", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, out.as_str(), err.as_str()), (0, "answered\n", ""));
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "review-read", "demo"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let value: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        value,
        serde_json::json!({"id":"demo","marks":{"root":"agree"},"stale":["gone"]})
    );
    assert!(tree.exists());
}

#[test]
fn review_read_rejects_corrupt_results_without_modifying_them() {
    let home = common::home("logic-tree", "review-corrupt");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "T",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let result = home.join("plugin-data/foundation/diagrams/demo.review.json");
    for bytes in [
        b"{".as_slice(),
        br#"{"version":2,"marks":{}}"#.as_slice(),
        br#"{"version":1,"marks":[]}"#.as_slice(),
        br#"{"version":1,"marks":{"root":"maybe"}}"#.as_slice(),
    ] {
        fs::write(&result, bytes).unwrap();
        let (code, out, err) = common::run(
            "diagram",
            &["tree", "review-status", "demo"],
            "",
            &[("HERMES_HOME", h)],
            &home,
        );
        assert_eq!((code, out.as_str(), err.as_str()), (4, "corrupt\n", ""));
        let before = fs::read(&result).unwrap();
        let (code, out, err) = common::run(
            "diagram",
            &["tree", "review-read", "demo"],
            "",
            &[("HERMES_HOME", h)],
            &home,
        );
        assert_eq!(code, 4);
        assert!(out.is_empty());
        assert!(!err.trim().is_empty());
        assert_eq!(fs::read(&result).unwrap(), before);
    }
}

#[cfg(unix)]
#[test]
fn review_rejects_symlink_results_and_missing_trees_and_bad_usage() {
    use std::os::unix::fs::symlink;

    let home = common::home("logic-tree", "review-symlink");
    let h = home.to_str().unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &[
            "tree",
            "create",
            "demo",
            "--title",
            "T",
            "--root-id",
            "root",
            "--root-label",
            "Root",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let result = home.join("plugin-data/foundation/diagrams/demo.review.json");
    let outside = common::home("logic-tree", "review-outside").join("result.json");
    fs::write(&outside, b"unchanged").unwrap();
    symlink(&outside, &result).unwrap();
    for verb in ["review-status", "review-read"] {
        let (code, _, err) = common::run(
            "diagram",
            &["tree", verb, "demo"],
            "",
            &[("HERMES_HOME", h)],
            &home,
        );
        assert_eq!(code, 1);
        assert!(err.contains("symlink"), "{err}");
        assert_eq!(fs::read(&outside).unwrap(), b"unchanged");
    }
    fs::remove_file(&result).unwrap();
    let (code, out, err) = common::run(
        "diagram",
        &["tree", "review-status", "missing"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((code, out.as_str(), err.as_str()), (3, "unanswered\n", ""));
    let (code, _, err) = common::run(
        "diagram",
        &["tree", "review-read", "missing"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("read diagram"));
    for args in [
        vec!["tree", "review-status"],
        vec!["tree", "review-status", "../bad"],
        vec!["tree", "review-read", "demo", "extra"],
    ] {
        let (code, _, _) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!(code, 2);
    }
}
