mod common;
use serde_json::Value;
use std::fs;

#[test]
fn form_answers_round_trip_by_stable_item_id_and_preserve_unicode() {
    let home = common::home("logic-form", "roundtrip");
    let env = [("HERMES_HOME", home.to_str().unwrap())];
    let run = |args: &[&str]| common::run("diagram", args, "", &env, &home);
    assert_eq!(run(&["form", "create", "survey", "--title", "申請"]).0, 0);
    for args in [
        vec![
            "form",
            "add",
            "survey",
            "--item-id",
            "one",
            "--kind",
            "single-choice",
            "--label",
            "選択",
            "a=青",
            "b=赤",
        ],
        vec![
            "form",
            "add",
            "survey",
            "--item-id",
            "many",
            "--kind",
            "multiple-choice",
            "--label",
            "複数",
            "x=X",
            "y=Y",
        ],
        vec![
            "form",
            "add",
            "survey",
            "--item-id",
            "confirm",
            "--kind",
            "yes-no",
            "--label",
            "確認",
        ],
        vec![
            "form",
            "add",
            "survey",
            "--item-id",
            "note",
            "--kind",
            "free-text",
            "--label",
            "自由記述",
        ],
    ] {
        assert_eq!(run(&args).0, 0);
    }
    let (code, status, _) = run(&["form", "status", "survey"]);
    assert_eq!((code, status.trim()), (3, "unanswered"));
    for args in [
        vec!["form", "answer", "survey", "one", "b"],
        vec!["form", "answer", "survey", "many", "x", "y"],
        vec!["form", "answer", "survey", "confirm", "yes"],
        vec![
            "form",
            "answer",
            "survey",
            "note",
            "日本語の全コミット文字列",
        ],
    ] {
        assert_eq!(run(&args).0, 0);
    }
    let (code, status, _) = run(&["form", "status", "survey"]);
    assert_eq!((code, status.trim()), (0, "answered"));
    let (code, output, _) = run(&["form", "read", "survey"]);
    assert_eq!(code, 0);
    let result: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(result["version"], 1);
    assert_eq!(result["answers"]["one"]["value"], "b");
    assert_eq!(
        result["answers"]["many"]["value"],
        serde_json::json!(["x", "y"])
    );
    assert_eq!(result["answers"]["confirm"]["value"], true);
    assert_eq!(
        result["answers"]["note"]["value"],
        "日本語の全コミット文字列"
    );
    assert!(home
        .join("plugin-data/foundation/diagrams/survey.json")
        .exists());
    assert!(home
        .join("plugin-data/foundation/diagrams/survey.result.json")
        .exists());
}

#[test]
fn empty_widget_selection_is_a_valid_unanswered_cli_result() {
    let home = common::home("logic-form", "empty-multiple");
    let env = [("HERMES_HOME", home.to_str().unwrap())];
    let run = |args: &[&str]| common::run("diagram", args, "", &env, &home);
    assert_eq!(run(&["form", "create", "survey", "--title", "Form"]).0, 0);
    assert_eq!(
        run(&[
            "form",
            "add",
            "survey",
            "--item-id",
            "many",
            "--kind",
            "multiple-choice",
            "--label",
            "複数",
            "x=X"
        ])
        .0,
        0
    );
    let result_path = home.join("plugin-data/foundation/diagrams/survey.result.json");
    fs::write(&result_path, r#"{"version":1,"answers":{}}"#).unwrap();
    let (code, status, _) = run(&["form", "status", "survey"]);
    assert_eq!((code, status.trim()), (3, "unanswered"));
    let (code, output, _) = run(&["form", "read", "survey"]);
    assert_eq!(code, 0);
    let result: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(result["answers"], serde_json::json!({}));
}

#[test]
fn multiple_choice_answer_can_be_cleared_without_changing_other_answers() {
    let home = common::home("logic-form", "clear-multiple");
    let env = [("HERMES_HOME", home.to_str().unwrap())];
    let run = |args: &[&str]| common::run("diagram", args, "", &env, &home);
    assert_eq!(run(&["form", "create", "survey", "--title", "Form"]).0, 0);
    assert_eq!(
        run(&[
            "form",
            "add",
            "survey",
            "--item-id",
            "many",
            "--kind",
            "multiple-choice",
            "--label",
            "複数",
            "x=X",
            "y=Y"
        ])
        .0,
        0
    );
    assert_eq!(
        run(&[
            "form",
            "add",
            "survey",
            "--item-id",
            "confirm",
            "--kind",
            "yes-no",
            "--label",
            "確認"
        ])
        .0,
        0
    );
    assert_eq!(run(&["form", "answer", "survey", "many", "x", "y"]).0, 0);
    assert_eq!(run(&["form", "answer", "survey", "confirm", "yes"]).0, 0);

    let result_path = home.join("plugin-data/foundation/diagrams/survey.result.json");
    let before = fs::read(&result_path).unwrap();
    let (code, _, _) = run(&["form", "answer", "survey", "many"]);
    assert_eq!(code, 2);
    assert_eq!(fs::read(&result_path).unwrap(), before);

    assert_eq!(run(&["form", "answer", "survey", "many", "--clear"]).0, 0);
    let (code, output, _) = run(&["form", "read", "survey"]);
    assert_eq!(code, 0);
    let result: Value = serde_json::from_str(&output).unwrap();
    assert!(result["answers"].get("many").is_none());
    assert_eq!(result["answers"]["confirm"]["value"], true);

    let (code, status, _) = run(&["form", "status", "survey"]);
    assert_eq!((code, status.trim()), (0, "answered"));
    assert_eq!(run(&["form", "answer", "survey", "many", "--clear"]).0, 0);
}

#[test]
fn clear_option_is_restricted_to_multiple_choice_and_preserves_results() {
    let home = common::home("logic-form", "clear-restricted");
    let env = [("HERMES_HOME", home.to_str().unwrap())];
    let run = |args: &[&str]| common::run("diagram", args, "", &env, &home);
    assert_eq!(run(&["form", "create", "survey", "--title", "Form"]).0, 0);
    assert_eq!(
        run(&[
            "form",
            "add",
            "survey",
            "--item-id",
            "one",
            "--kind",
            "single-choice",
            "--label",
            "Choice",
            "a=A"
        ])
        .0,
        0
    );
    assert_eq!(run(&["form", "answer", "survey", "one", "a"]).0, 0);
    let result_path = home.join("plugin-data/foundation/diagrams/survey.result.json");
    let before = fs::read(&result_path).unwrap();
    let (code, _, _) = run(&["form", "answer", "survey", "one", "--clear"]);
    assert_eq!(code, 1);
    assert_eq!(fs::read(&result_path).unwrap(), before);
}

#[test]
fn invalid_form_answers_and_corrupt_result_are_distinct_and_non_destructive() {
    let home = common::home("logic-form", "invalid");
    let env = [("HERMES_HOME", home.to_str().unwrap())];
    let run = |args: &[&str]| common::run("diagram", args, "", &env, &home);
    assert_eq!(run(&["form", "create", "survey", "--title", "Form"]).0, 0);
    assert_eq!(
        run(&[
            "form",
            "add",
            "survey",
            "--item-id",
            "one",
            "--kind",
            "single-choice",
            "--label",
            "Choice",
            "a=A"
        ])
        .0,
        0
    );
    let (code, _, _) = run(&["form", "answer", "survey", "one", "not-an-option"]);
    assert_ne!(code, 0);
    let p = home.join("plugin-data/foundation/diagrams/survey.result.json");
    assert!(!p.exists());
    fs::write(
        &p,
        r#"{"version":1,"answers":{"one":{"kind":"yes-no","value":true}}}"#,
    )
    .unwrap();
    let original = fs::read(&p).unwrap();
    let (code, status, _) = run(&["form", "status", "survey"]);
    assert_eq!((code, status.trim()), (4, "corrupt"));
    let (code, _, _) = run(&["form", "answer", "survey", "one", "a"]);
    assert_eq!(code, 4);
    assert_eq!(fs::read(&p).unwrap(), original);
}

#[test]
fn partially_answered_form_reads_saved_answers_but_is_not_in_default_list() {
    let home = common::home("logic-form", "partial-reopen");
    let env = [("HERMES_HOME", home.to_str().unwrap())];
    let run = |args: &[&str]| common::run("diagram", args, "", &env, &home);
    assert_eq!(run(&["form", "create", "survey", "--title", "確認"]).0, 0);
    for (id, kind, label) in [("first", "yes-no", "確認"), ("second", "free-text", "詳細")] {
        assert_eq!(
            run(&[
                "form",
                "add",
                "survey",
                "--item-id",
                id,
                "--kind",
                kind,
                "--label",
                label
            ])
            .0,
            0
        );
    }
    assert_eq!(run(&["form", "answer", "survey", "first", "yes"]).0, 0);

    let (code, status, _) = run(&["form", "status", "survey"]);
    assert_eq!((code, status.trim()), (0, "answered"));
    let (code, output, _) = run(&["form", "read", "survey"]);
    assert_eq!(code, 0);
    let result: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(result["answers"].as_object().unwrap().len(), 1);
    assert_eq!(result["answers"]["first"]["value"], true);
    assert!(result["answers"].get("second").is_none());

    let (code, output, _) = run(&[]);
    assert_eq!(code, 0);
    let listed: Value = serde_json::from_str(&output).unwrap();
    assert!(!listed
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["id"] == "survey"));
}
