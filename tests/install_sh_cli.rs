use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

const VERSION: &str = "9.8.7-test";

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "foundation-install-sh-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn checked_output(program: &str, args: &[&str], current_dir: &std::path::Path) -> Output {
    let output = Command::new(program)
        .args(args)
        .current_dir(current_dir)
        .output()
        .unwrap_or_else(|error| panic!("could not run {program}: {error}"));
    assert!(
        output.status.success(),
        "{program} {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(target_os = "linux")]
fn run_with_pty(
    command: &str,
    input: &[u8],
    base_url: &str,
    envs: &[(&str, &std::path::Path)],
    mode: Option<&str>,
) -> Option<Output> {
    assert!(
        Command::new("script").arg("--version").output().is_ok(),
        "util-linux script is required for PTY integration tests"
    );
    let mut child = Command::new("script");
    child.args(["-q", "-e", "-c", command, "/dev/null"]);
    child.env("FOUNDATION_BASE_URL", base_url);
    for (name, value) in envs {
        child.env(name, value);
    }
    if let Some(mode) = mode {
        child.env("HERMES_TEST_MODE", mode);
    } else {
        child.env_remove("HERMES_TEST_MODE");
    }
    let mut child = child
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("could not start PTY session");
    child.stdin.take().unwrap().write_all(input).unwrap();
    Some(child.wait_with_output().unwrap())
}

#[cfg(target_os = "linux")]
#[test]
fn installs_archive_and_enables_hermes_plugin() {
    let temp = TestDir::new();
    let root = &temp.0;
    let release = root.join("release");
    let payload = release.join("foundation");
    let install_dir = root.join("hermes home");
    let fake_bin = root.join("fake-bin");
    let hermes_log = root.join("hermes-args");
    let external_dirs_file = root.join("external-dirs.json");
    let display_file = root.join("display-interface");
    let isolated_home = root.join("isolated-home");
    let crontab_file = root.join("test-crontab");
    fs::create_dir_all(&isolated_home).unwrap();
    let git_repo = root.join("legacy-source");
    let worktree = root.join("legacy worktree");
    fs::create_dir_all(&git_repo).unwrap();
    checked_output("git", &["init", git_repo.to_str().unwrap()], root);
    checked_output(
        "git",
        &[
            "-C",
            git_repo.to_str().unwrap(),
            "config",
            "user.email",
            "test@example.invalid",
        ],
        root,
    );
    checked_output(
        "git",
        &[
            "-C",
            git_repo.to_str().unwrap(),
            "config",
            "user.name",
            "Test",
        ],
        root,
    );
    fs::write(git_repo.join("tracked"), "test\n").unwrap();
    checked_output(
        "git",
        &["-C", git_repo.to_str().unwrap(), "add", "tracked"],
        root,
    );
    checked_output(
        "git",
        &["-C", git_repo.to_str().unwrap(), "commit", "-m", "initial"],
        root,
    );
    checked_output(
        "git",
        &[
            "-C",
            git_repo.to_str().unwrap(),
            "worktree",
            "add",
            worktree.to_str().unwrap(),
            "-b",
            "legacy-worktree",
        ],
        root,
    );
    fs::create_dir_all(isolated_home.join("bin")).unwrap();
    fs::write(
        isolated_home.join("bin/foundation-prune"),
        format!(
            "cd /\ncd -- '{}'\ncd {}\ncd {}\n",
            worktree.display(),
            git_repo.display(),
            git_repo.display()
        ),
    )
    .unwrap();

    fs::create_dir_all(payload.join("bin")).unwrap();
    fs::create_dir_all(payload.join("adapters/hermes/plugin")).unwrap();
    fs::create_dir_all(payload.join("adapters/shared")).unwrap();
    fs::create_dir_all(payload.join("adapters/hermes/widgets")).unwrap();
    fs::write(payload.join("bin/foundation"), "new foundation binary\n").unwrap();
    fs::write(payload.join("VERSION"), format!("{VERSION}\n")).unwrap();
    fs::write(
        payload.join("adapters/hermes/plugin/manifest.yaml"),
        "name: foundation\n",
    )
    .unwrap();
    fs::write(
        payload.join("adapters/shared/content.md"),
        "new shared tree\n",
    )
    .unwrap();
    fs::write(
        payload.join("adapters/hermes/widgets/foundation-diagram.mjs"),
        "// Managed by foundation. Do not edit this copy.\nexport default 'widget v1';\n",
    )
    .unwrap();
    fs::create_dir_all(payload.join("scripts")).unwrap();
    fs::write(
        payload.join("scripts/foundation-prune.sh"),
        "#!/bin/sh\nexit 0\n",
    )
    .unwrap();
    for script in [
        "install-prune.sh",
        "configure-tui-interface.sh",
        "prune-migrate-legacy.py",
        "prune-update-crontab.py",
    ] {
        fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("scripts")
                .join(script),
            payload.join("scripts").join(script),
        )
        .unwrap();
    }
    checked_output(
        "chmod",
        &[
            "+x",
            payload.join("scripts/install-prune.sh").to_str().unwrap(),
        ],
        root,
    );
    fs::write(
        &crontab_file,
        format!("# unrelated foundation-prune note\n30 4 * * * /home/test/bin/foundation-prune-extra\n30 4 * * * {} >> {}/infra/logs/foundation-prune.log 2>&1\n30 4 * * * ~/bin/foundation-prune\n30 5 * * * {}/bin/foundation-prune >> {}/infra/logs/foundation-prune.log 2>&1\n", isolated_home.join("bin/foundation-prune").display(), isolated_home.display(), isolated_home.display(), isolated_home.display()),
    )
    .unwrap();
    checked_output(
        "chmod",
        &["+x", payload.join("bin/foundation").to_str().unwrap()],
        root,
    );

    let archive = "foundation-x86_64-unknown-linux-musl.tar.gz";
    checked_output("tar", &["-czf", archive, "foundation"], &release);
    let checksum = checked_output("sha256sum", &[archive], &release);
    let checksum_text = String::from_utf8(checksum.stdout).unwrap();
    fs::write(
        release.join(format!("{archive}.sha256")),
        format!(
            "{}  {archive}\n",
            checksum_text.split_whitespace().next().unwrap()
        ),
    )
    .unwrap();

    fs::create_dir_all(&fake_bin).unwrap();
    let fake_crontab = fake_bin.join("crontab");
    fs::write(
        &fake_crontab,
        "#!/bin/sh\nif [ \"$1\" = -l ]; then [ -f \"$CRONTAB_TEST_FILE\" ] || { echo 'no crontab for test' >&2; exit 1; }; cat \"$CRONTAB_TEST_FILE\"; else [ \"${CRONTAB_FAIL_INSTALL:-}\" != 1 ] || exit 2; cp \"$1\" \"$CRONTAB_TEST_FILE\"; fi\n",
    )
    .unwrap();
    checked_output("chmod", &["+x", fake_crontab.to_str().unwrap()], root);
    fs::write(&external_dirs_file, "[\"/existing/skills\"]\n").unwrap();
    fs::write(&display_file, "plain\n").unwrap();
    let hermes = fake_bin.join("hermes");
    fs::write(
        &hermes,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$HERMES_TEST_LOG\"\ncase \"$1:$2\" in\n  config:get)\n    case \"${HERMES_TEST_MODE:-}\" in\n      get-fail) printf 'config get failed for skills.external_dirs\\n' >&2; exit 3 ;;\n      invalid-json) printf '{invalid\\n'; exit 0 ;;\n      invalid-shape) printf '%s\\n' '{\"private-setting\":\"do not expose\"}'; exit 0 ;;\n      missing-config) printf '[]\\n'; exit 0 ;;\n    esac\n    if [ -f \"$HERMES_TEST_EXTERNAL_DIRS_FILE\" ]; then cat \"$HERMES_TEST_EXTERNAL_DIRS_FILE\"; else printf '[]\\n'; fi ;;\n  config:set)\n    if [ \"$3\" = display.interface ]; then\n      [ \"${HERMES_TEST_MODE:-}\" != display-set-fail ] || { printf 'display config rejected\\n' >&2; exit 5; }\n      printf '%s\\n' \"$4\" > \"$HERMES_TEST_DISPLAY_FILE\"\n    else\n      if [ \"${HERMES_TEST_MODE:-}\" = set-fail ]; then printf 'config set rejected skills.external_dirs\\n' >&2; exit 4; fi\n      printf '%s\\n' \"$4\" > \"$HERMES_TEST_EXTERNAL_DIRS_FILE\"\n    fi ;;\n  plugins:enable) printf 'plugins:\\n  enabled:\\n    - foundation\\nother-setting: preserved\\n' > \"$HERMES_HOME/config.yaml\" ;;\n  *) exit 2 ;;\nesac\n",
    )
    .unwrap();
    checked_output("chmod", &["+x", hermes.to_str().unwrap()], root);

    fs::create_dir_all(install_dir.join("bin")).unwrap();
    fs::create_dir_all(install_dir.join("foundation/obsolete")).unwrap();
    fs::write(
        install_dir.join("config.yaml"),
        "plugins:\n  enabled: []\nother-setting: preserved\n",
    )
    .unwrap();
    fs::write(
        install_dir.join("shell-hooks-allowlist.json"),
        "{\"allowlist\": []}\n",
    )
    .unwrap();
    fs::create_dir_all(install_dir.join("tui-widgets")).unwrap();
    fs::write(
        install_dir.join("tui-widgets/my-unrelated-widget.mjs"),
        "export default 'untouched';\n",
    )
    .unwrap();
    fs::write(install_dir.join("bin/foundation"), "old binary\n").unwrap();
    fs::write(
        install_dir.join("foundation/obsolete/old.txt"),
        "old shared tree\n",
    )
    .unwrap();

    let base_url = format!("file://{}", release.display());
    let system_path = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|dir| !dir.to_string_lossy().contains("mise/shims"))
        .collect::<Vec<_>>();
    let system_path = std::env::join_paths(system_path).unwrap();
    let path = format!("{}:{}", fake_bin.display(), system_path.to_string_lossy());
    let output = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--hermes-home", install_dir.to_str().unwrap()])
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("PATH", &path)
        .env("HERMES_TEST_LOG", &hermes_log)
        .env("HERMES_TEST_EXTERNAL_DIRS_FILE", &external_dirs_file)
        .env("HERMES_TEST_DISPLAY_FILE", &display_file)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "install.sh exited {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stdout.contains(&format!("Downloading {archive} (latest)")));
    assert!(stdout.contains("SHA256 verified."));
    assert!(stdout.contains(&format!("Installed foundation {VERSION}")));
    assert!(stdout.contains("no controlling terminal is available"));
    assert!(stdout.contains(&format!(
        "HERMES_HOME={} hermes config set display.interface tui",
        shell_quote(&install_dir.to_string_lossy())
    )));
    assert!(stdout.contains("hermes config set display.interface tui"));
    assert!(stdout.contains(&format!(
        "binary: {}",
        install_dir.join("bin/foundation").display()
    )));
    assert!(stdout.contains(&format!(
        "files : {}",
        install_dir.join("foundation").display()
    )));
    assert!(stderr.is_empty(), "unexpected stderr: {stderr}");

    assert_eq!(
        fs::read(install_dir.join("bin/foundation")).unwrap(),
        b"new foundation binary\n"
    );
    assert_eq!(
        fs::read_to_string(install_dir.join("foundation/VERSION")).unwrap(),
        format!("{VERSION}\n")
    );
    assert_eq!(
        fs::read_to_string(install_dir.join("foundation/adapters/shared/content.md")).unwrap(),
        "new shared tree\n"
    );
    assert_eq!(
        fs::read_to_string(install_dir.join("tui-widgets/foundation-diagram.mjs")).unwrap(),
        "// Managed by foundation. Do not edit this copy.\nexport default 'widget v1';\n"
    );
    assert_eq!(
        fs::read_to_string(install_dir.join("tui-widgets/my-unrelated-widget.mjs")).unwrap(),
        "export default 'untouched';\n"
    );
    assert!(!install_dir.join("foundation/obsolete").exists());
    assert_eq!(
        fs::read_to_string(&hermes_log).unwrap(),
        format!(
            "config get skills.external_dirs --json\nconfig set skills.external_dirs [\"/existing/skills\", \"{}\"]\nplugins enable foundation\n",
            install_dir.join("foundation/skills").display()
        )
    );
    assert_eq!(
        fs::read_to_string(&external_dirs_file).unwrap(),
        format!(
            "[\"/existing/skills\", \"{}\"]\n",
            install_dir.join("foundation/skills").display()
        )
    );
    assert_eq!(
        fs::read_to_string(install_dir.join("config.yaml")).unwrap(),
        "plugins:\n  enabled:\n    - foundation\nother-setting: preserved\n"
    );
    let cron_after_install = fs::read_to_string(&crontab_file).unwrap();
    assert!(cron_after_install.contains("# unrelated foundation-prune note"));
    assert!(cron_after_install.contains("/home/test/bin/foundation-prune-extra"));
    assert_eq!(
        cron_after_install
            .lines()
            .filter(|line| *line == "# foundation-prune")
            .count(),
        1
    );
    assert!(cron_after_install.contains(&format!(
        "30 4 * * * '{}' >> {}/infra/logs/foundation-prune.log 2>&1",
        install_dir
            .join("foundation/scripts/foundation-prune.sh")
            .display(),
        isolated_home.display()
    )));
    assert!(cron_after_install.contains(&format!(
        "30 5 * * * {}/bin/foundation-prune >> {}/infra/logs/foundation-prune.log 2>&1",
        isolated_home.display(),
        isolated_home.display()
    )));
    let cron_backups = fs::read_dir(isolated_home.join(".local/state/foundation"))
        .unwrap()
        .filter_map(Result::ok)
        .collect::<Vec<_>>();
    assert!(
        !cron_backups.is_empty(),
        "existing crontab was not backed up"
    );
    assert!(cron_backups.iter().any(|backup| {
        fs::read_to_string(backup.path())
            .unwrap()
            .contains("~/bin/foundation-prune")
    }));
    assert_eq!(
        fs::read_to_string(isolated_home.join(".config/foundation/prune-repositories")).unwrap(),
        format!("{}\n{}\n", worktree.display(), git_repo.display())
    );
    assert_eq!(
        fs::read_to_string(install_dir.join("foundation/scripts/foundation-prune.sh")).unwrap(),
        "#!/bin/sh\nexit 0\n"
    );
    assert_eq!(
        fs::read_to_string(install_dir.join("shell-hooks-allowlist.json")).unwrap(),
        "{\"allowlist\": []}\n"
    );
    let installer = concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh");
    let command = format!(
        "sh '{}' --hermes-home '{}'",
        installer,
        install_dir.display()
    );
    let mut rerun = Command::new("script")
        .args(["-q", "-e", "-c", &command, "/dev/null"])
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("PATH", &path)
        .env("HERMES_TEST_LOG", &hermes_log)
        .env("HERMES_TEST_EXTERNAL_DIRS_FILE", &external_dirs_file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    rerun.stdin.take().unwrap().write_all(b"n\n").unwrap();
    let rerun = rerun.wait_with_output().unwrap();
    assert!(
        rerun.status.success(),
        "idempotent reinstall failed: {}",
        String::from_utf8_lossy(&rerun.stderr)
    );
    let rerun_output = String::from_utf8_lossy(&rerun.stdout);
    assert!(rerun_output.contains("Set Hermes display.interface to tui? [Y/n]"));
    assert!(rerun_output.contains("Foundation TUI widgets require the Hermes TUI interface"));
    assert!(!fs::read_to_string(&hermes_log)
        .unwrap()
        .contains("config set display.interface tui"));
    assert_eq!(fs::read_to_string(&display_file).unwrap(), "plain\n");

    let prompt_command = format!(
        "sh {} --hermes-home {}",
        shell_quote(installer),
        shell_quote(&install_dir.to_string_lossy())
    );
    let envs = [
        ("HOME", isolated_home.as_path()),
        ("CRONTAB_TEST_FILE", crontab_file.as_path()),
        ("PATH", std::path::Path::new(&path)),
        ("HERMES_TEST_LOG", hermes_log.as_path()),
        (
            "HERMES_TEST_EXTERNAL_DIRS_FILE",
            external_dirs_file.as_path(),
        ),
        ("HERMES_TEST_DISPLAY_FILE", display_file.as_path()),
    ];
    for (input, expected) in [
        (b"y\n".as_slice(), "tui\n"),
        (b"\n".as_slice(), "tui\n"),
        (b"maybe\ny\n".as_slice(), "tui\n"),
    ] {
        let output = run_with_pty(&prompt_command, input, &base_url, &envs, None).unwrap();
        assert!(
            output.status.success(),
            "prompt install failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(fs::read_to_string(&display_file).unwrap(), expected);
        if input.starts_with(b"maybe") {
            assert!(String::from_utf8_lossy(&output.stdout).contains("Please answer y or n."));
        }
    }
    let before_eof = fs::read_to_string(&display_file).unwrap();
    let eof = run_with_pty(&prompt_command, b"", &base_url, &envs, None).unwrap();
    assert!(eof.status.success());
    assert_eq!(fs::read_to_string(&display_file).unwrap(), before_eof);
    let before_failure = fs::read_to_string(&display_file).unwrap();
    let failed = run_with_pty(
        &prompt_command,
        b"y\n",
        &base_url,
        &envs,
        Some("display-set-fail"),
    )
    .unwrap();
    assert!(!failed.status.success());
    assert!(
        String::from_utf8_lossy(&failed.stdout).contains("setting was not confirmed")
            || String::from_utf8_lossy(&failed.stderr).contains("setting was not confirmed"),
        "failed prompt missing error: stdout={} stderr={}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert_eq!(fs::read_to_string(&display_file).unwrap(), before_failure);
    assert_eq!(
        fs::read_to_string(isolated_home.join(".config/foundation/prune-repositories")).unwrap(),
        format!("{}\n{}\n", worktree.display(), git_repo.display())
    );
    let cron_after_rerun = fs::read_to_string(&crontab_file).unwrap();
    assert_eq!(
        cron_after_rerun
            .lines()
            .filter(|line| *line == "# foundation-prune")
            .count(),
        1
    );
    assert!(cron_after_rerun.contains("# unrelated foundation-prune note"));
    assert!(cron_after_rerun.contains(&format!(
        "30 4 * * * '{}' >> {}/infra/logs/foundation-prune.log 2>&1",
        install_dir
            .join("foundation/scripts/foundation-prune.sh")
            .display(),
        isolated_home.display()
    )));

    fs::write(
        payload.join("adapters/hermes/widgets/foundation-diagram.mjs"),
        "// Managed by foundation. Do not edit this copy.\nexport default 'widget v2';\n",
    )
    .unwrap();
    checked_output("tar", &["-czf", archive, "foundation"], &release);
    let checksum = checked_output("sha256sum", &[archive], &release);
    let checksum_text = String::from_utf8(checksum.stdout).unwrap();
    fs::write(
        release.join(format!("{archive}.sha256")),
        format!(
            "{}  {archive}\n",
            checksum_text.split_whitespace().next().unwrap()
        ),
    )
    .unwrap();
    let updated = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--hermes-home", install_dir.to_str().unwrap()])
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("PATH", &path)
        .env("HERMES_TEST_LOG", &hermes_log)
        .env("HERMES_TEST_EXTERNAL_DIRS_FILE", &external_dirs_file)
        .env("HERMES_TEST_DISPLAY_FILE", &display_file)
        .output()
        .unwrap();
    assert!(
        updated.status.success(),
        "widget update failed: {}",
        String::from_utf8_lossy(&updated.stderr)
    );
    assert_eq!(
        fs::read_to_string(install_dir.join("tui-widgets/foundation-diagram.mjs")).unwrap(),
        "// Managed by foundation. Do not edit this copy.\nexport default 'widget v2';\n"
    );
    fs::write(
        install_dir.join("tui-widgets/foundation-diagram.mjs"),
        "user-owned widget\n",
    )
    .unwrap();
    let collision = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--hermes-home", install_dir.to_str().unwrap()])
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("PATH", &path)
        .env("HERMES_TEST_LOG", &hermes_log)
        .env("HERMES_TEST_EXTERNAL_DIRS_FILE", &external_dirs_file)
        .env("HERMES_TEST_DISPLAY_FILE", &display_file)
        .output()
        .unwrap();
    assert!(
        !collision.status.success(),
        "widget name collision should fail"
    );
    assert_eq!(
        fs::read_to_string(install_dir.join("tui-widgets/foundation-diagram.mjs")).unwrap(),
        "user-owned widget\n"
    );
    fs::write(
        install_dir.join("tui-widgets/foundation-diagram.mjs"),
        "// Managed by foundation. Do not edit this copy.\nexport default 'widget v2';\n",
    )
    .unwrap();

    let changed_install_dir = root.join("changed hermes home");
    let changed_home = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--hermes-home", changed_install_dir.to_str().unwrap()])
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("PATH", &path)
        .env("HERMES_TEST_LOG", &hermes_log)
        .env("HERMES_TEST_EXTERNAL_DIRS_FILE", &external_dirs_file)
        .env("HERMES_TEST_DISPLAY_FILE", &display_file)
        .output()
        .unwrap();
    assert!(
        changed_home.status.success(),
        "install with changed --hermes-home failed: {}",
        String::from_utf8_lossy(&changed_home.stderr)
    );
    let cron_after_changed_home = fs::read_to_string(&crontab_file).unwrap();
    assert_eq!(
        cron_after_changed_home
            .lines()
            .filter(|line| *line == "# foundation-prune")
            .count(),
        1,
        "expected one managed cron marker"
    );
    let managed_jobs = cron_after_changed_home
        .lines()
        .zip(cron_after_changed_home.lines().skip(1))
        .filter(|(marker, job)| {
            *marker == "# foundation-prune"
                && job.starts_with("30 4 * * * ")
                && job.contains("/scripts/foundation-prune.sh")
        })
        .map(|(_, job)| job)
        .collect::<Vec<_>>();
    assert_eq!(managed_jobs.len(), 1, "expected one managed prune job");
    assert!(managed_jobs[0].contains(&format!(
        "'{}' >> {}/infra/logs/foundation-prune.log 2>&1",
        changed_install_dir
            .join("foundation/scripts/foundation-prune.sh")
            .display(),
        isolated_home.display()
    )));
    assert!(!managed_jobs[0].contains(&install_dir.display().to_string()));
    assert!(cron_after_changed_home.contains("# unrelated foundation-prune note"));
    assert!(cron_after_changed_home.contains("/home/test/bin/foundation-prune-extra"));
    assert!(cron_after_changed_home.contains(&format!(
        "30 5 * * * {}/bin/foundation-prune",
        isolated_home.display()
    )));

    let prune_config = isolated_home.join(".config/foundation/prune-repositories");
    fs::remove_file(&prune_config).unwrap();
    fs::write(isolated_home.join("bin/foundation-prune"), "cd \"$HOME\"\n").unwrap();
    let legacy_cron = format!(
        "30 4 * * * {} >> {}/infra/logs/foundation-prune.log 2>&1\n",
        isolated_home.join("bin/foundation-prune").display(),
        isolated_home.display()
    );
    fs::write(&crontab_file, &legacy_cron).unwrap();
    let ambiguous = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--hermes-home", install_dir.to_str().unwrap()])
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("PATH", &path)
        .env("HERMES_TEST_LOG", &hermes_log)
        .env("HERMES_TEST_EXTERNAL_DIRS_FILE", &external_dirs_file)
        .env("HERMES_TEST_DISPLAY_FILE", &display_file)
        .output()
        .unwrap();
    assert!(ambiguous.status.success());
    let ambiguous_stderr = String::from_utf8_lossy(&ambiguous.stderr);
    assert!(ambiguous_stderr.contains("ambiguous legacy prune command"));
    assert!(
        !prune_config.exists(),
        "ambiguous migration must not create config"
    );
    let cron_after_ambiguous = fs::read_to_string(&crontab_file).unwrap();
    assert_eq!(
        cron_after_ambiguous, legacy_cron,
        "failed migration must preserve legacy cron without adding a new prune job"
    );
    let baseline_external_dirs = fs::read(&external_dirs_file).unwrap();
    for (mode, expected) in [
        ("get-fail", "config get failed for skills.external_dirs"),
        ("invalid-json", "invalid JSON at line 1, column 2"),
        (
            "invalid-shape",
            "expected skills.external_dirs to be a JSON list of strings",
        ),
        ("set-fail", "config set rejected skills.external_dirs"),
    ] {
        let failed = Command::new("sh")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
            .args(["--hermes-home", install_dir.to_str().unwrap()])
            .env("FOUNDATION_BASE_URL", &base_url)
            .env("HOME", &isolated_home)
            .env("CRONTAB_TEST_FILE", &crontab_file)
            .env("PATH", &path)
            .env("HERMES_TEST_EXTERNAL_DIRS_FILE", &external_dirs_file)
            .env("HERMES_TEST_LOG", &hermes_log)
            .env("HERMES_TEST_MODE", mode)
            .output()
            .unwrap();
        assert!(!failed.status.success(), "{mode} should fail");
        let stderr = String::from_utf8_lossy(&failed.stderr);
        assert!(stderr.contains(expected), "{mode}: {stderr}");
        assert!(
            !stderr.contains("private-setting") && !stderr.contains("do not expose"),
            "{mode} leaked unrelated config: {stderr}"
        );
        assert_eq!(
            fs::read(&external_dirs_file).unwrap(),
            baseline_external_dirs
        );
    }

    let missing_config_home = root.join("missing-config-home");
    assert!(!missing_config_home.join("config.yaml").exists());
    fs::remove_file(&crontab_file).unwrap();
    let missing_config_external_dirs = root.join("missing-config-external-dirs.json");
    let missing_config = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--hermes-home", missing_config_home.to_str().unwrap()])
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("PATH", &path)
        .env(
            "HERMES_TEST_EXTERNAL_DIRS_FILE",
            &missing_config_external_dirs,
        )
        .env("HERMES_TEST_LOG", &hermes_log)
        .env("HERMES_TEST_MODE", "missing-config")
        .output()
        .unwrap();
    assert!(
        missing_config.status.success(),
        "missing config was not initialized: {}",
        String::from_utf8_lossy(&missing_config.stderr)
    );
    assert!(
        !crontab_file.exists(),
        "failed legacy migration must not register an empty prune job"
    );
    let missing_config_dirs: serde_json::Value =
        serde_json::from_slice(&fs::read(&missing_config_external_dirs).unwrap()).unwrap();
    assert_eq!(
        missing_config_dirs,
        serde_json::json!([missing_config_home
            .join("foundation/skills")
            .display()
            .to_string()])
    );
    fs::write(&prune_config, "").unwrap();
    fs::write(&crontab_file, "30 8 * * * unrelated-job\n").unwrap();
    let cron_before_backup_failure = fs::read(&crontab_file).unwrap();
    let fail_bin = root.join("fail-bin");
    fs::create_dir_all(&fail_bin).unwrap();
    let fail_cp = fail_bin.join("cp");
    fs::write(&fail_cp, "#!/bin/sh\nexit 19\n").unwrap();
    checked_output("chmod", &["+x", fail_cp.to_str().unwrap()], root);
    let fail_path = format!("{}:{}", fail_bin.display(), path);
    let backup_failure = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--hermes-home", install_dir.to_str().unwrap()])
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("PATH", &fail_path)
        .env("HERMES_TEST_EXTERNAL_DIRS_FILE", &external_dirs_file)
        .env("HERMES_TEST_LOG", &hermes_log)
        .output()
        .unwrap();
    assert!(
        !backup_failure.status.success(),
        "backup failure must abort cron update"
    );
    assert_eq!(fs::read(&crontab_file).unwrap(), cron_before_backup_failure);
    assert!(missing_config_home.join("config.yaml").exists());

    assert!(stdout.contains("hermes plugins disable foundation"));

    // Re-run with all installer utilities available except for Hermes itself.
    let no_hermes_bin = root.join("no-hermes-bin");
    fs::create_dir_all(&no_hermes_bin).unwrap();
    for utility in [
        "curl",
        "tar",
        "gzip",
        "sha256sum",
        "install",
        "mktemp",
        "python3",
        "uname",
        "cat",
        "mkdir",
        "mv",
        "rm",
        "ln",
        "sh",
    ] {
        let Some(path) = std::env::split_paths(&system_path)
            .map(|dir| dir.join(utility))
            .find(|path| path.is_file())
        else {
            panic!("missing test utility {utility}");
        };
        #[cfg(unix)]
        std::os::unix::fs::symlink(path, no_hermes_bin.join(utility)).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&fake_crontab, no_hermes_bin.join("crontab")).unwrap();
    let missing_home = root.join("missing-hermes-home");
    let missing = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--hermes-home", missing_home.to_str().unwrap()])
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("PATH", &no_hermes_bin)
        .output()
        .unwrap();
    assert!(!missing.status.success());
    let missing_stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(
        missing_stderr.contains("hermes CLI not found"),
        "unexpected missing-Hermes stderr: {missing_stderr}"
    );
    assert!(missing_home.join("bin/foundation").is_file());
    assert!(missing_home.join("foundation/VERSION").is_file());

    let physical_home = root.join("physical-plugin-home");
    let physical_plugin = physical_home.join("plugins/foundation");
    fs::create_dir_all(&physical_plugin).unwrap();
    fs::write(
        physical_plugin.join("owned.txt"),
        "leave this plugin alone\n",
    )
    .unwrap();
    let physical_before = fs::read(physical_plugin.join("owned.txt")).unwrap();
    let physical_log = root.join("physical-hermes-args");
    let physical = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--hermes-home", physical_home.to_str().unwrap()])
        .env("FOUNDATION_BASE_URL", &base_url)
        .env("HOME", &isolated_home)
        .env("CRONTAB_TEST_FILE", &crontab_file)
        .env("PATH", &path)
        .env("HERMES_TEST_LOG", &physical_log)
        .env("HERMES_TEST_EXTERNAL_DIRS_FILE", &external_dirs_file)
        .env("HERMES_TEST_DISPLAY_FILE", &display_file)
        .output()
        .unwrap();
    assert!(!physical.status.success());
    let physical_stderr = String::from_utf8_lossy(&physical.stderr);
    assert!(
        physical_stderr.contains("not a symlink")
            || physical_stderr.contains("not a symbolic link"),
        "unexpected physical-plugin stderr: {physical_stderr}"
    );
    assert_eq!(
        fs::read(physical_plugin.join("owned.txt")).unwrap(),
        physical_before
    );
    assert!(!physical_log.exists(), "Hermes CLI must not be called");
    assert!(physical_home.join("foundation/VERSION").is_file());
}

#[test]
fn prune_runner_handles_multiple_repositories_without_real_pruning() {
    let temp = TestDir::new();
    let home = temp.0.join("home");
    let bin = temp.0.join("bin");
    let first = temp.0.join("repo one");
    let second = temp.0.join("repo-two");
    fs::create_dir_all(home.join(".config/foundation")).unwrap();
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();
    let config = home.join(".config/foundation/prune-repositories");
    fs::write(
        &config,
        format!(
            "# comment\n{}\nrelative/path\n{}\n{}\n",
            first.display(),
            temp.0.join("missing").display(),
            second.display()
        ),
    )
    .unwrap();
    let log = temp.0.join("commands.log");
    let fake_git = bin.join("git");
    fs::write(
        &fake_git,
        "#!/bin/sh\nprintf 'git %s cwd=%s\\n' \"$*\" \"$PWD\" >> \"$PRUNE_TEST_LOG\"\nif [ \"$1\" = -C ]; then exit 0; fi\nexit 0\n",
    )
    .unwrap();
    let fake_wt = bin.join("wt");
    fs::write(
        &fake_wt,
        "#!/bin/sh\nprintf 'wt %s cwd=%s\\n' \"$*\" \"$PWD\" >> \"$PRUNE_TEST_LOG\"\nexit 0\n",
    )
    .unwrap();
    checked_output(
        "chmod",
        &["+x", fake_git.to_str().unwrap(), fake_wt.to_str().unwrap()],
        &temp.0,
    );
    let system_path = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|dir| !dir.to_string_lossy().contains("mise/shims"))
        .collect::<Vec<_>>();
    let path = std::env::join_paths(std::iter::once(bin.clone()).chain(system_path)).unwrap();
    let output = Command::new("sh")
        .args([concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/scripts/foundation-prune.sh"
        )])
        .env("HOME", &home)
        .env("PATH", &path)
        .env("PRUNE_TEST_LOG", &log)
        .output()
        .unwrap();
    assert!(
        !output.status.success(),
        "invalid entries should be reported"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("skipping non-absolute path: relative/path"));
    assert!(stderr.contains("skipping missing or non-git repository"));
    let calls = fs::read_to_string(log).unwrap();
    assert_eq!(
        calls.matches("git -C ").count(),
        2,
        "each valid repo should be checked"
    );
    assert_eq!(calls.matches("git fetch --prune origin").count(), 2);
    assert_eq!(calls.matches("wt step prune --foreground").count(), 2);
    assert!(calls.contains(&format!("cwd={}", first.display())));
    assert!(calls.contains(&format!("cwd={}", second.display())));
}

#[test]
fn rejects_removed_enable_options() {
    let temp = TestDir::new();
    let home = temp.0.join("home");
    let bin = temp.0.join("bin");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&bin).unwrap();
    let crontab_file = temp.0.join("crontab");
    let crontab = bin.join("crontab");
    fs::write(&crontab, "#!/bin/sh\nexit 0\n").unwrap();
    checked_output("chmod", &["+x", crontab.to_str().unwrap()], &temp.0);
    let system_path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(
        std::env::split_paths(&system_path)
            .filter(|dir| !dir.to_string_lossy().contains("mise/shims"))
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let path = format!("{}:{}", bin.display(), path.to_string_lossy());
    for option in ["--enable-hooks", "--enable-plugin"] {
        let output = Command::new("sh")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
            .arg(option)
            .env("HOME", &home)
            .env("PATH", &path)
            .env("CRONTAB_TEST_FILE", &crontab_file)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{option} unexpectedly succeeded");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(&format!("unknown argument: {option}")));
    }
}

#[test]
fn shipped_widget_has_the_name_and_marker_install_sh_requires() {
    let widget = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/adapters/hermes/widgets/foundation-diagram.mjs"
    ))
    .unwrap();
    assert_eq!(
        widget.lines().next().unwrap(),
        "// Managed by foundation. Do not edit this copy."
    );
}
