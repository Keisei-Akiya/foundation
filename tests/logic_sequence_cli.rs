mod common;
use serde_json::Value;
use std::fs;
#[test]
fn creates_edits_and_renders_sequence_with_japanese() {
    let home = common::home("logic-sequence", "main");
    let h = home.to_str().unwrap();
    for args in [
        vec![
            "sequence",
            "create",
            "chat",
            "--title",
            "会話",
            "--participant",
            "利用者",
        ],
        vec!["sequence", "participant-add", "chat", "サービス"],
        vec![
            "sequence",
            "event-add",
            "chat",
            "--id",
            "request",
            "--from",
            "利用者",
            "--to",
            "サービス",
            "--message=検索要求",
        ],
        vec![
            "sequence",
            "event-add",
            "chat",
            "--id",
            "reply",
            "--from",
            "サービス",
            "--to",
            "利用者",
            "--message=結果返却",
        ],
    ] {
        let (c, _, e) = common::run("diagram", &args, "", &[("HERMES_HOME", h)], &home);
        assert_eq!((c, e.as_str()), (0, ""));
    }
    let path = home.join("plugin-data/foundation/diagrams/chat.json");
    let d: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(d["type"], "sequence");
    assert_eq!(d["body"]["participants"].as_array().unwrap().len(), 2);
    assert_eq!(d["body"]["events"].as_array().unwrap().len(), 2);
    let (c, out, e) = common::run(
        "diagram",
        &["sequence", "render", "chat", "--width", "32"],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!((c, e.as_str()), (0, ""));
    assert!(out.contains("会話") && out.contains("検索要求") && out.contains("利用者 -> サービス"));
    assert!(out
        .lines()
        .all(|line| unicode_width::UnicodeWidthStr::width(line) <= 32));
}
#[test]
fn rejects_sequence_event_with_unknown_participant_without_overwrite() {
    let home = common::home("logic-sequence", "invalid");
    let h = home.to_str().unwrap();
    let (c, _, _) = common::run(
        "diagram",
        &[
            "sequence",
            "create",
            "bad",
            "--title",
            "会話",
            "--participant",
            "A",
        ],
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
            "sequence",
            "event-add",
            "bad",
            "--id",
            "x",
            "--from",
            "A",
            "--to",
            "B",
            "--message=不正",
        ],
        "",
        &[("HERMES_HOME", h)],
        &home,
    );
    assert_eq!(c, 1);
    assert!(e.contains("unknown participant"));
    assert_eq!(fs::read(p).unwrap(), before);
}

#[test]
fn sequence_event_set_and_remove_preserve_other_events() {
    let home = common::home("logic-sequence", "partial");
    let h = home.to_str().unwrap();
    let create = [
        "sequence",
        "create",
        "chat",
        "--title",
        "会話",
        "--participant",
        "利用者",
    ];
    assert_eq!(
        common::run("diagram", &create, "", &[("HERMES_HOME", h)], &home).0,
        0
    );
    let add_participant = ["sequence", "participant-add", "chat", "サービス"];
    assert_eq!(
        common::run(
            "diagram",
            &add_participant,
            "",
            &[("HERMES_HOME", h)],
            &home
        )
        .0,
        0
    );
    for (id, message) in [("request", "要求"), ("reply", "応答")] {
        let message_arg = format!("--message={message}");
        let add = [
            "sequence",
            "event-add",
            "chat",
            "--id",
            id,
            "--from",
            "利用者",
            "--to",
            "サービス",
            message_arg.as_str(),
        ];
        assert_eq!(
            common::run("diagram", &add, "", &[("HERMES_HOME", h)], &home).0,
            0
        );
    }
    let update = [
        "sequence",
        "event-set",
        "chat",
        "--id",
        "request",
        "--from",
        "利用者",
        "--to",
        "サービス",
        "--message=更新要求",
    ];
    assert_eq!(
        common::run("diagram", &update, "", &[("HERMES_HOME", h)], &home).0,
        0
    );
    let remove = ["sequence", "event-remove", "chat", "reply"];
    assert_eq!(
        common::run("diagram", &remove, "", &[("HERMES_HOME", h)], &home).0,
        0
    );
    let path = home.join("plugin-data/foundation/diagrams/chat.json");
    let doc: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(doc["body"]["events"].as_array().unwrap().len(), 1);
    assert_eq!(doc["body"]["events"][0]["message"], "更新要求");
}
