mod common;

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn commit(dir: &Path, file: &str, body: &str) {
    std::fs::write(dir.join(file), body).unwrap();
    git(dir, &["add", file]);
    git(dir, &["commit", "-q", "-m", &format!("{file} {body}")]);
}

struct Fixture {
    work: PathBuf,
    other: PathBuf,
}

/// origin (bare) with main, plus `work` and `other` clones.
fn fixture(name: &str) -> Fixture {
    let root = common::home("push-rebase", name);
    let origin = root.join("origin.git");
    let work = root.join("work");
    let other = root.join("other");
    std::fs::create_dir_all(&origin).unwrap();
    git(&origin, &["init", "-q", "--bare", "-b", "main"]);
    git(&root, &["clone", "-q", origin.to_str().unwrap(), "work"]);
    git(&work, &["checkout", "-q", "-b", "main"]);
    commit(&work, "base.txt", "base");
    git(&work, &["push", "-q", "origin", "main"]);
    git(&root, &["clone", "-q", origin.to_str().unwrap(), "other"]);
    git(&work, &["remote", "set-head", "origin", "main"]);
    Fixture { work, other }
}

fn hook_payload(payload: &Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_foundation"))
        .arg("push-rebase")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start foundation");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    serde_json::from_slice(&output.stdout).expect("hook emits JSON")
}

fn hook(dir: &Path, command: &str) -> Value {
    hook_payload(&json!({
        "profile": "default",
        "tool_name": "terminal",
        "tool_input": {"command": command},
        "cwd": dir,
    }))
}

fn is_ancestor(dir: &Path, ancestor: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["merge-base", "--is-ancestor", ancestor, "HEAD"])
        .status()
        .unwrap()
        .success()
}

#[test]
fn ignores_commands_that_are_not_push() {
    let f = fixture("not-push");
    assert_eq!(hook(&f.work, "git status"), json!({}));
    assert_eq!(hook(&f.work, "echo push"), json!({}));
}

#[test]
fn rebases_branch_cut_from_main_onto_origin_main() {
    let f = fixture("from-main");
    git(&f.work, &["checkout", "-q", "-b", "feat/a"]);
    commit(&f.work, "a.txt", "a");
    commit(&f.other, "main2.txt", "m2");
    git(&f.other, &["push", "-q", "origin", "main"]);

    let result = hook(&f.work, "git push -u origin feat/a");

    assert_eq!(result["action"], "modify", "{result}");
    let command = result["args"]["command"].as_str().unwrap();
    assert!(command.ends_with("git push -u origin feat/a"), "{command}");
    assert!(!command.contains("--force"), "{command}");
    assert!(is_ancestor(&f.work, "origin/main"));
}

#[test]
fn rebased_branch_already_on_remote_pushes_with_lease() {
    let f = fixture("lease");
    git(&f.work, &["checkout", "-q", "-b", "feat/b"]);
    commit(&f.work, "b.txt", "b");
    git(&f.work, &["push", "-q", "origin", "feat/b"]);
    let pushed = git(&f.work, &["rev-parse", "HEAD"]);
    commit(&f.other, "main2.txt", "m2");
    git(&f.other, &["push", "-q", "origin", "main"]);

    let result = hook(&f.work, "git push");

    assert_eq!(result["action"], "modify", "{result}");
    let command = result["args"]["command"].as_str().unwrap();
    assert!(
        command.contains(&format!("git push --force-with-lease=feat/b:{pushed}")),
        "{command}"
    );
    assert!(is_ancestor(&f.work, "origin/main"));
}

#[test]
fn rebases_onto_parent_dev_branch_instead_of_main() {
    let f = fixture("from-dev");
    git(&f.work, &["checkout", "-q", "-b", "dev"]);
    commit(&f.work, "dev.txt", "d1");
    git(&f.work, &["push", "-q", "origin", "dev"]);
    git(&f.work, &["checkout", "-q", "-b", "feat/c"]);
    commit(&f.work, "c.txt", "c");
    git(&f.other, &["fetch", "-q", "origin"]);
    git(&f.other, &["checkout", "-q", "-b", "dev", "origin/dev"]);
    commit(&f.other, "dev2.txt", "d2");
    git(&f.other, &["push", "-q", "origin", "dev"]);
    git(&f.other, &["checkout", "-q", "main"]);
    commit(&f.other, "main2.txt", "m2");
    git(&f.other, &["push", "-q", "origin", "main"]);

    let result = hook(&f.work, "git push origin HEAD");

    assert_eq!(result["action"], "modify", "{result}");
    assert!(is_ancestor(&f.work, "origin/dev"));
    assert!(!is_ancestor(&f.work, "origin/main"));
}

#[test]
fn conflict_aborts_rebase_and_blocks() {
    let f = fixture("conflict");
    git(&f.work, &["checkout", "-q", "-b", "feat/d"]);
    commit(&f.work, "base.txt", "mine");
    let before = git(&f.work, &["rev-parse", "HEAD"]);
    commit(&f.other, "base.txt", "theirs");
    git(&f.other, &["push", "-q", "origin", "main"]);

    let result = hook(&f.work, "git push");

    assert_eq!(result["action"], "block", "{result}");
    assert_eq!(git(&f.work, &["rev-parse", "HEAD"]), before);
    assert_eq!(git(&f.work, &["status", "--porcelain"]), "");
}

#[test]
fn dirty_tracked_files_block_before_rebase() {
    let f = fixture("dirty");
    git(&f.work, &["checkout", "-q", "-b", "feat/e"]);
    commit(&f.work, "e.txt", "e");
    commit(&f.other, "main2.txt", "m2");
    git(&f.other, &["push", "-q", "origin", "main"]);
    std::fs::write(f.work.join("e.txt"), "changed").unwrap();

    assert_eq!(hook(&f.work, "git push")["action"], "block");
}

#[test]
fn up_to_date_branch_is_left_alone() {
    let f = fixture("up-to-date");
    git(&f.work, &["checkout", "-q", "-b", "feat/f"]);
    commit(&f.work, "f.txt", "f");

    assert_eq!(hook(&f.work, "git push -u origin feat/f"), json!({}));
}

#[test]
fn shared_branch_is_never_rebased() {
    let f = fixture("on-main");
    commit(&f.other, "main2.txt", "m2");
    git(&f.other, &["push", "-q", "origin", "main"]);

    assert_eq!(hook(&f.work, "git push"), json!({}));
    assert!(!is_ancestor(&f.work, "origin/main"));
}

#[test]
fn custom_remote_refspec_and_user_force_are_untouched() {
    let f = fixture("custom");
    git(&f.work, &["checkout", "-q", "-b", "feat/g"]);
    commit(&f.work, "g.txt", "g");
    let before = git(&f.work, &["rev-parse", "HEAD"]);
    commit(&f.other, "main2.txt", "m2");
    git(&f.other, &["push", "-q", "origin", "main"]);

    for command in [
        "git push upstream feat/g",
        "git push origin HEAD:refs/heads/other",
        "git push --force origin feat/g",
        "git push --delete origin feat/g",
    ] {
        assert_eq!(hook(&f.work, command), json!({}), "{command}");
    }
    assert_eq!(git(&f.work, &["rev-parse", "HEAD"]), before);
}

#[test]
fn chained_push_is_blocked() {
    let f = fixture("chained");
    for command in [
        "git add . && git push",
        "git push; echo done",
        "git push | cat",
    ] {
        assert_eq!(hook(&f.work, command)["action"], "block", "{command}");
    }
}

#[test]
fn only_applies_to_default_profile_and_terminal() {
    let f = fixture("scope");
    for payload in [
        json!({"profile":"other","tool_name":"terminal","tool_input":{"command":"git add . && git push"},"cwd":f.work}),
        json!({"profile":"default","tool_name":"browser","tool_input":{"command":"git add . && git push"},"cwd":f.work}),
    ] {
        assert_eq!(hook_payload(&payload), json!({}));
    }
}
