use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run_raw(input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_foundation"))
        .arg("worktrunk-guard")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start foundation");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write input");
    child.wait_with_output().expect("wait for foundation")
}

fn run(command: &str) -> Value {
    let output = run_raw(
        &json!({
            "profile": "default",
            "tool_name": "terminal",
            "tool_input": {"command": command}
        })
        .to_string(),
    );
    serde_json::from_slice(&output.stdout).expect("guard emits JSON")
}

fn assert_blocked(command: &str) {
    let result = run(command);
    assert_eq!(result["action"], "block", "command: {command}");
    assert!(result["message"].as_str().is_some(), "command: {command}");
}

fn assert_allowed(command: &str) {
    let result = run(command);
    assert_eq!(result, json!({}), "command: {command}");
}

#[test]
fn blocks_direct_branch_and_worktree_creation() {
    for command in [
        "git switch --create feature",
        "git switch -cfeature",
        "git checkout -b feature",
        "git worktree add ../feature feature",
        "git branch feature",
        "git branch -c old new",
        "git branch -cfoo new",
    ] {
        assert_blocked(command);
    }
}

#[test]
fn detects_nested_shell_commands_with_environment_and_global_options() {
    assert_blocked("sh -c 'git switch -c feature'");
    assert_blocked("FOO=bar env BAZ=qux bash -c 'git -C repo -c user.name=Agent --git-dir=.git switch --create feature'");
    assert_blocked("git -C repo --work-tree=repo -c core.bare=false checkout -B feature");
}

#[test]
fn shell_comment_newline_starts_a_new_segment() {
    assert_blocked("echo ok # comment\ngit switch -c feature");
    assert_allowed("echo ok # git switch -c feature\n git status");
}

#[test]
fn preserves_allowed_branch_deletion_reads_and_worktrunk() {
    for command in [
        "git branch -d old",
        "git branch -D old",
        "git branch --delete old",
        "git branch --list",
        "git branch --show-current",
        "wt switch --create feature --no-cd",
        "wt remove old",
    ] {
        assert_allowed(command);
    }
}

#[test]
fn only_applies_to_default_profile_and_terminal() {
    for payload in [
        json!({"profile":"other","tool_name":"terminal","tool_input":{"command":"git switch -c feature"}}),
        json!({"profile":"default","tool_name":"browser","tool_input":{"command":"git switch -c feature"}}),
    ] {
        let output = run_raw(&payload.to_string());
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            serde_json::from_slice::<Value>(&output.stdout).unwrap(),
            json!({})
        );
    }
}

#[test]
fn malformed_commands_and_payloads_fail_closed() {
    assert_blocked("git switch -c 'unterminated");
    assert_blocked("git switch -c feature\\");
    let output = run_raw("{");
    assert_eq!(output.status.code(), Some(0));
    let result: Value = serde_json::from_slice(&output.stdout).expect("guard emits JSON");
    assert_eq!(result["action"], "block");
    let output =
        run_raw(&json!({"profile":"default","tool_name":"terminal","tool_input":{}}).to_string());
    let result: Value = serde_json::from_slice(&output.stdout).expect("guard emits JSON");
    assert_eq!(result["action"], "block");
}
