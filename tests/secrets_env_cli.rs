use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("foundation-secrets-{}-{name}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn fake_bws(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("bws");
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn run(dir: &Path, bws: &Path, manifest: &str, cmd: &[&str]) -> std::process::Output {
    let m = dir.join("manifest");
    fs::write(&m, manifest).unwrap();
    Command::new(env!("CARGO_BIN_EXE_foundation"))
        .args(["secrets-env", "exec", "--manifest"])
        .arg(&m)
        .arg("--")
        .args(cmd)
        .env("FOUNDATION_BWS_BIN", bws)
        .env("BWS_ACCESS_TOKEN", "dummy-token")
        .output()
        .unwrap()
}

#[test]
fn injects_secret_into_child_env_and_hides_token() {
    let dir = scratch("ok");
    let bws = fake_bws(&dir, r#"echo '[{"key":"K","value":"v-123"}]'"#);
    let out = run(
        &dir,
        &bws,
        "MY_ENV=K\n",
        &["sh", "-c", "echo $MY_ENV:${BWS_ACCESS_TOKEN:-none}"],
    );
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "v-123:none");
}

#[test]
fn missing_secret_fails_without_running_command() {
    let dir = scratch("missing");
    let bws = fake_bws(&dir, r#"echo '[{"key":"other","value":"SECRETVALUE"}]'"#);
    let out = run(&dir, &bws, "MY_ENV=K\n", &["sh", "-c", "echo ran"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&out.stderr).contains("SECRETVALUE"));
}

#[test]
fn bws_failure_fails_closed() {
    let dir = scratch("fail");
    let bws = fake_bws(&dir, "exit 3");
    let out = run(&dir, &bws, "MY_ENV=K\n", &["sh", "-c", "echo ran"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
}
