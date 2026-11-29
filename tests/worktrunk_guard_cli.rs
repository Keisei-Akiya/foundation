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
fn characterizes_command_decisions_before_refactoring() {
    let cases = [
        ("git switch -c feature", true),
        ("git switch -cfeature", true),
        ("git switch --create=feature", true),
        ("git checkout -b feature", true),
        ("git checkout -B feature", true),
        ("git checkout --orphan feature", true),
        ("git worktree add ../feature feature", true),
        ("git branch feature", true),
        ("git branch -c old new", true),
        ("git branch -d old", false),
        ("git branch --list", false),
        ("git branch --show-current", false),
        ("env git switch -c x", true),
        ("sudo git switch -c x", true),
        ("command git switch -c x", true),
        ("nohup git switch -c x", true),
        ("VAR=1 git switch -c x", true),
        ("bash -c 'git switch -c x'", true),
        ("bash -c 'bash -c \"git switch -c x\"'", true),
        ("echo ok # comment\ngit switch -c f", true),
        ("git status; git switch -c x", true),
        ("git status && git switch -c x", true),
        ("git status | git switch -c x", true),
        ("(git switch -c x)", true),
        ("git status)git switch -c x", true),
        ("git status\ngit switch -c x", true),
        ("git switch -c 'feature branch'", true),
        ("git switch -c feature\\ branch", true),
        ("git switch -c 'unterminated", true),
        ("git switch -c feature\\", true),
        ("git -C dir -c k=v switch -c x", true),
        ("git --git-dir=x switch -c x", true),
        ("git branch --list feature", false),
        ("git branch -d feature", false),
        ("git switch feature", false),
        ("git worktree list", false),
        ("git switch -C feature", true),
        ("git switch --force-create=feature", true),
        ("git switch --orphan feature", true),
        ("git checkout -bfeature", true),
        ("git checkout -Bfeature", true),
        ("git worktree add --detach ../feature", true),
        ("git branch -M old new", true),
        ("git branch --move old new", true),
        ("git branch -f feature", true),
        ("git branch -m old new", true),
        ("git branch --copy old new", true),
        ("git branch -D old", false),
        ("git branch --delete old", false),
        ("git branch -r", false),
        ("git branch -a", false),
        ("git branch --contains HEAD", false),
        ("git branch --merged", false),
        ("git branch --format=%(refname)", false),
        ("git status", false),
        ("git switch main", false),
        ("git checkout main", false),
        ("git worktree prune", false),
        ("env -u HOME git switch -c x", true),
        ("sudo -u rocky git checkout -b x", true),
        ("command -- git branch feature", true),
        ("nohup env X=1 git worktree add ../x", true),
        ("A=1 B=2 git checkout -B x", true),
        ("sh -c 'git checkout --orphan x'", true),
        ("bash -c 'git branch x'", true),
        ("git status; git branch feature", true),
        ("git status && git worktree add ../x", true),
        ("git status | git checkout -b x", true),
        ("(git branch feature)", true),
        ("echo safe\ngit branch feature", true),
        ("git switch -c \\\"feature name\\\"", true),
        ("git branch --list 'feature*'", false),
        ("git branch --show-current; git status", false),
        ("git -C repo switch -c x", true),
        ("git -c key=value branch feature", true),
        ("git --work-tree=repo checkout -b x", true),
        ("git --namespace=ns worktree add ../x", true),
        ("git --unknown-option switch -c x", true),
        ("git switch -c", true),
        ("git checkout -b", true),
        ("git worktree add", true),
        ("git branch -c old", true),
        ("echo # comment\ngit checkout -b x", true),
        ("git switch main\ngit branch feature", true),
        ("git branch -d old; git branch feature", true),
        ("git branch --list; git switch -c x", true),
        ("echo 'git switch -c x'", false),
        ("echo git switch -c x", false),
        ("git switch --detach main", false),
        ("git checkout --detach main", false),
        ("git worktree lock path", false),
        ("git branch --remotes", false),
    ];

    for (command, blocked) in cases {
        let result = run(command);
        if blocked {
            assert_eq!(result["action"], "block", "command: {command}");
            let expected = if command.contains("unterminated") || command.ends_with(char::from(92))
            {
                "Git branch policy hook failed while parsing the terminal command; blocked fail-closed.".to_owned()
            } else {
                format!("{MESSAGE} Detected: {}.", reason_for(command))
            };
            assert_eq!(result["message"], expected, "command: {command}");
        } else {
            assert_eq!(result, json!({}), "command: {command}");
        }
    }
}

fn reason_for(command: &str) -> &'static str {
    if command.contains("git branch --list; git switch") {
        "git switch branch creation"
    } else if command.contains("worktree add") {
        "git worktree add"
    } else if command.contains("checkout") {
        "git checkout branch creation"
    } else if command.contains("branch -c") || command.contains("branch --copy") {
        "git branch creation/copy"
    } else if command.contains("branch ") {
        "git branch creation or mutation"
    } else {
        "git switch branch creation"
    }
}

const MESSAGE: &str = "Direct Git branch/worktree creation is disallowed by the default Hermes policy. Use `wt switch --create <branch> --no-cd` instead. No branch naming or base rule is implied.";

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
