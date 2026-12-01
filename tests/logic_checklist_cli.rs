mod common;
use serde_json::Value;
use std::fs;
#[test]
fn checklist_status_is_separate_atomic_and_readable() {
    let home = common::home("logic-checklist", "state");
    let h = home.to_str().unwrap();
    let env = [("HERMES_HOME", h)];
    let (code, _, _) = common::run(
        "diagram",
        &["checklist", "create", "release", "--title", "公開チェック"],
        "",
        &env,
        &home,
    );
    assert_eq!(code, 0);
    let (code, out, _) = common::run(
        "diagram",
        &["checklist", "status", "release"],
        "",
        &env,
        &home,
    );
    assert_eq!((code, out.as_str()), (3, "unanswered\n"));
    for args in [
        vec![
            "checklist",
            "add",
            "release",
            "--item-id",
            "docs",
            "--label",
            "説明を確認",
        ],
        vec![
            "checklist",
            "add",
            "release",
            "--item-id",
            "tests",
            "--label",
            "テストを実行",
        ],
    ] {
        let (code, _, err) = common::run("diagram", &args, "", &env, &home);
        assert_eq!((code, err.as_str()), (0, ""));
    }
    let (code, _, err) = common::run(
        "diagram",
        &["checklist", "check", "release", "docs", "checked"],
        "",
        &env,
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let (code, out, err) = common::run(
        "diagram",
        &["checklist", "read", "release"],
        "",
        &env,
        &home,
    );
    assert_eq!((code, err.as_str()), (0, ""));
    let value: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(value["checks"]["docs"], true);
    assert!(home
        .join("plugin-data/foundation/diagrams/release.json")
        .exists());
    let state_path = home.join("plugin-data/foundation/diagrams/release.checklist.json");
    assert!(state_path.exists());
    let (code, out, _) = common::run(
        "diagram",
        &["checklist", "render", "release"],
        "",
        &env,
        &home,
    );
    assert_eq!(code, 0);
    assert!(out.contains("[✓] 説明を確認") && out.contains("[?] テストを実行"));
}
#[test]
fn corrupt_state_is_distinct_from_unanswered_and_bad_items_are_rejected() {
    let home = common::home("logic-checklist", "corrupt");
    let h = home.to_str().unwrap();
    let env = [("HERMES_HOME", h)];
    common::run(
        "diagram",
        &["checklist", "create", "c", "--title", "項目"],
        "",
        &env,
        &home,
    );
    let (code, _, err) = common::run(
        "diagram",
        &["checklist", "add", "c", "--item-id", "x", "--label", ""],
        "",
        &env,
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("label"));
    let path = home.join("plugin-data/foundation/diagrams/c.checklist.json");
    fs::write(path, "{").unwrap();
    let (code, out, _) = common::run("diagram", &["checklist", "status", "c"], "", &env, &home);
    assert_eq!((code, out.as_str()), (4, "corrupt\n"));
    let (code, _, err) = common::run("diagram", &["checklist", "render", "c"], "", &env, &home);
    assert_eq!(code, 4);
    assert!(err.contains("corrupt"));
}

#[test]
fn checklist_cli_refuses_writes_while_widget_owns_the_shared_lock() {
    let home = common::home("logic-checklist", "write-lock");
    let h = home.to_str().unwrap();
    let env = [("HERMES_HOME", h)];
    common::run(
        "diagram",
        &["checklist", "create", "locked", "--title", "確認"],
        "",
        &env,
        &home,
    );
    let dir = home.join("plugin-data/foundation/diagrams");
    fs::write(dir.join(".locked.write.lock"), "widget owns lock").unwrap();
    let (code, _, err) = common::run(
        "diagram",
        &["checklist", "check", "locked", "item", "checked"],
        "",
        &env,
        &home,
    );
    assert_eq!(code, 1);
    assert!(err.contains("write lock"));
    assert!(!dir.join("locked.checklist.json").exists());
    assert!(dir.join(".locked.write.lock").exists());
}
