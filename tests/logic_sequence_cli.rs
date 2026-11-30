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
