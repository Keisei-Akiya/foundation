#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("foundation-tui-update-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn serve(responses: Vec<Vec<u8>>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let mut requests = Vec::new();
        for body in responses {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0_u8; 1];
            while !request.ends_with(b"\r\n\r\n") {
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            requests.push(
                String::from_utf8_lossy(&request)
                    .lines()
                    .next()
                    .unwrap()
                    .to_owned(),
            );
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(&body).unwrap();
        }
        requests
    });
    (format!("http://{address}"), server)
}

fn run_with_pty(
    home: &Path,
    url: &str,
    record: &Path,
    input: &[u8],
    path: &std::ffi::OsStr,
) -> Output {
    assert!(
        Command::new("script").arg("--version").output().is_ok(),
        "util-linux script is required"
    );
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let command = format!(
        "{} update --hermes-home {}",
        quote(env!("CARGO_BIN_EXE_foundation")),
        quote(&home.to_string_lossy())
    );
    let mut child = Command::new("script")
        .args(["-q", "-e", "-c", &command, "/dev/null"])
        .env("HOME", home)
        .env_remove("HERMES_HOME")
        .env("FOUNDATION_RELEASE_API_URL", format!("{url}/api"))
        .env("FOUNDATION_INSTALLER_BASE_URL", format!("{url}/raw"))
        .env("FOUNDATION_TEST_RECORD", record)
        .env("PATH", path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn run_without_tty(
    home: &Path,
    url: &str,
    path: &std::ffi::OsStr,
    installer_base: Option<&str>,
) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_foundation"));
    command
        .args(["update", "--hermes-home", &home.to_string_lossy()])
        .env("HOME", home)
        .env_remove("HERMES_HOME")
        .env("FOUNDATION_RELEASE_API_URL", format!("{url}/api"))
        .env("FOUNDATION_INSTALLER_BASE_URL", format!("{url}/raw"))
        .env("PATH", path);
    if let Some(base) = installer_base {
        command.env("FOUNDATION_BASE_URL", base);
    }
    command.output().unwrap()
}

fn path_with_fake_bin(fake_bin: &Path) -> std::ffi::OsString {
    std::env::join_paths(
        std::iter::once(fake_bin.to_path_buf())
            .chain([PathBuf::from("/usr/bin"), PathBuf::from("/bin")]),
    )
    .unwrap()
}

#[test]
fn no_op_update_prompts_once_and_does_not_reinstall() {
    let temp = Temp::new();
    let home = temp.0.join("hermes home 'quoted");
    fs::create_dir_all(home.join("foundation")).unwrap();
    fs::write(
        home.join("foundation/VERSION"),
        format!("{}\n", env!("CARGO_PKG_VERSION")),
    )
    .unwrap();
    let fake_bin = temp.0.join("bin");
    fs::create_dir_all(&fake_bin).unwrap();
    fs::write(
        fake_bin.join("hermes"),
        "#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"$FOUNDATION_TEST_RECORD\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(fake_bin.join("hermes"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let record = temp.0.join("calls");
    let (url, server) = serve(vec![format!(
        r#"{{"tag_name":"v{}"}}"#,
        env!("CARGO_PKG_VERSION")
    )
    .into_bytes()]);
    let output = run_with_pty(&home, &url, &record, b"y\n", &path_with_fake_bin(&fake_bin));
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout)
            .matches("Set Hermes display.interface to tui?")
            .count(),
        1
    );
    assert_eq!(
        fs::read_to_string(record).unwrap(),
        "config\nset\ndisplay.interface\ntui\n"
    );
    assert_eq!(
        server.join().unwrap().len(),
        1,
        "no-op update fetched installer"
    );
}

#[test]
fn partial_eof_does_not_apply_tui_setting() {
    let temp = Temp::new();
    let home = temp.0.join("hermes home");
    fs::create_dir_all(home.join("foundation")).unwrap();
    fs::write(
        home.join("foundation/VERSION"),
        format!("{}\n", env!("CARGO_PKG_VERSION")),
    )
    .unwrap();
    let fake_bin = temp.0.join("bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let record = temp.0.join("calls");
    fs::write(
        fake_bin.join("hermes"),
        "#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"$FOUNDATION_TEST_RECORD\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(fake_bin.join("hermes"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let (url, server) = serve(vec![format!(
        r#"{{"tag_name":"v{}"}}"#,
        env!("CARGO_PKG_VERSION")
    )
    .into_bytes()]);
    let output = run_with_pty(
        &home,
        &url,
        &record,
        b"y\x04",
        &path_with_fake_bin(&fake_bin),
    );
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("No answer was received"));
    assert!(!record.exists(), "partial EOF must not apply setting");
    assert_eq!(server.join().unwrap().len(), 1);
}

#[test]
fn actual_update_prompt_is_served_once_by_downloaded_installer() {
    let temp = Temp::new();
    let home = temp.0.join("hermes home");
    fs::create_dir_all(&home).unwrap();
    let fake_bin = temp.0.join("bin");
    fs::create_dir_all(&fake_bin).unwrap();
    fs::write(
        fake_bin.join("hermes"),
        "#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"$FOUNDATION_TEST_RECORD\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(fake_bin.join("hermes"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let record = temp.0.join("calls");
    let latest = "99.0.0";
    let api = format!(r#"{{"tag_name":"v{latest}"}}"#);
    let installer = "#!/bin/sh\nexec 3<>/dev/tty\nprintf 'Set Hermes display.interface to tui? [Y/n] ' >&3\nIFS= read -r answer <&3\nif [ \"$answer\" = y ]; then hermes config set display.interface tui; fi\nprintf 'installer completed\\n'\n";
    let (url, server) = serve(vec![api.into_bytes(), installer.as_bytes().to_vec()]);
    let output = run_with_pty(&home, &url, &record, b"y\n", &path_with_fake_bin(&fake_bin));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        stdout
            .matches("Set Hermes display.interface to tui?")
            .count(),
        1
    );
    assert!(stdout.contains("installer completed"));
    assert_eq!(
        fs::read_to_string(record).unwrap(),
        "config\nset\ndisplay.interface\ntui\n"
    );
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].contains(&format!("/raw/v{latest}/install.sh")));
}

#[test]
fn no_tty_manual_command_handles_quoted_hermes_home() {
    let temp = Temp::new();
    let home = temp.0.join("hermes home 'quoted");
    fs::create_dir_all(home.join("foundation")).unwrap();
    fs::write(
        home.join("foundation/VERSION"),
        format!("{}\n", env!("CARGO_PKG_VERSION")),
    )
    .unwrap();
    let fake_bin = temp.0.join("bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let record = temp.0.join("hermes-home-record");
    fs::write(
        fake_bin.join("hermes"),
        "#!/bin/sh\nprintf '%s' \"$HERMES_HOME\" > \"$FOUNDATION_TEST_RECORD\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(fake_bin.join("hermes"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let (url, server) = serve(vec![format!(
        r#"{{"tag_name":"v{}"}}"#,
        env!("CARGO_PKG_VERSION")
    )
    .into_bytes()]);
    let path = path_with_fake_bin(&fake_bin);
    let output = run_without_tty(&home, &url, &path, None);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let command = stdout
        .lines()
        .find(|line| line.starts_with("HERMES_HOME="))
        .expect("manual command should be printed");
    let executed = Command::new("sh")
        .args(["-c", command])
        .env("HOME", &home)
        .env("FOUNDATION_TEST_RECORD", &record)
        .env("PATH", &path)
        .output()
        .unwrap();
    assert!(executed.status.success());
    assert_eq!(fs::read_to_string(record).unwrap(), home.to_string_lossy());
    assert_eq!(server.join().unwrap().len(), 1);
}

#[test]
fn no_tty_manual_command_resolves_relative_hermes_home_before_printing() {
    let temp = Temp::new();
    let origin = temp.0.join("origin");
    let later = temp.0.join("later");
    let relative_home = PathBuf::from("relative-hermes-home");
    let expected_home = origin.join(&relative_home);
    fs::create_dir_all(expected_home.join("foundation")).unwrap();
    fs::create_dir_all(&later).unwrap();
    fs::write(
        expected_home.join("foundation/VERSION"),
        format!("{}\n", env!("CARGO_PKG_VERSION")),
    )
    .unwrap();
    let fake_bin = temp.0.join("bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let record = temp.0.join("hermes-home-record");
    fs::write(
        fake_bin.join("hermes"),
        "#!/bin/sh\nprintf '%s' \"$HERMES_HOME\" > \"$FOUNDATION_TEST_RECORD\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(fake_bin.join("hermes"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let (url, server) = serve(vec![format!(
        r#"{{"tag_name":"v{}"}}"#,
        env!("CARGO_PKG_VERSION")
    )
    .into_bytes()]);
    let path = path_with_fake_bin(&fake_bin);
    let output = Command::new(env!("CARGO_BIN_EXE_foundation"))
        .args(["update", "--hermes-home"])
        .arg(&relative_home)
        .current_dir(&origin)
        .env("HOME", &temp.0)
        .env_remove("HERMES_HOME")
        .env("FOUNDATION_RELEASE_API_URL", format!("{url}/api"))
        .env("FOUNDATION_INSTALLER_BASE_URL", format!("{url}/raw"))
        .env("PATH", &path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let command = stdout
        .lines()
        .find(|line| line.starts_with("HERMES_HOME="))
        .expect("manual command should be printed");
    let executed = Command::new("sh")
        .args(["-c", command])
        .current_dir(&later)
        .env("HOME", &temp.0)
        .env("FOUNDATION_TEST_RECORD", &record)
        .env("PATH", &path)
        .output()
        .unwrap();
    assert!(executed.status.success());
    assert_eq!(
        fs::read_to_string(record).unwrap(),
        expected_home.to_string_lossy()
    );
    assert_eq!(server.join().unwrap().len(), 1);
}

#[test]
fn downloaded_installer_manual_command_handles_quoted_hermes_home() {
    let temp = Temp::new();
    let home = temp.0.join("hermes home 'quoted");
    let payload = temp.0.join("payload/foundation");
    let release = temp.0.join("release");
    fs::create_dir_all(payload.join("bin")).unwrap();
    fs::create_dir_all(payload.join("adapters/hermes/widgets")).unwrap();
    fs::create_dir_all(payload.join("scripts")).unwrap();
    fs::create_dir_all(&release).unwrap();
    fs::write(payload.join("bin/foundation"), "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            payload.join("bin/foundation"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    fs::write(payload.join("VERSION"), "99.0.0\n").unwrap();
    fs::write(
        payload.join("adapters/hermes/widgets/foundation-diagram.mjs"),
        "// Managed by foundation. Do not edit this copy.\n",
    )
    .unwrap();
    fs::write(
        payload.join("scripts/install-prune.sh"),
        "#!/bin/sh\nexit 0\n",
    )
    .unwrap();
    fs::write(
        payload.join("scripts/configure-tui-interface.sh"),
        include_bytes!("../scripts/configure-tui-interface.sh"),
    )
    .unwrap();
    let archive = "foundation-x86_64-unknown-linux-musl.tar.gz";
    let archive_path = release.join(archive);
    assert!(Command::new("tar")
        .args(["-czf", archive_path.to_str().unwrap(), "-C"])
        .arg(payload.parent().unwrap())
        .arg("foundation")
        .status()
        .unwrap()
        .success());
    let checksum = Command::new("sha256sum")
        .arg(&archive_path)
        .output()
        .unwrap();
    assert!(checksum.status.success());
    let hash = String::from_utf8(checksum.stdout).unwrap();
    fs::write(
        release.join(format!("{archive}.sha256")),
        format!("{}  {archive}\n", hash.split_whitespace().next().unwrap()),
    )
    .unwrap();

    let fake_bin = temp.0.join("bin");
    fs::create_dir_all(&fake_bin).unwrap();
    let record = temp.0.join("hermes-home-record");
    fs::write(
        fake_bin.join("hermes"),
        "#!/bin/sh\nprintf '%s\\t%s\\t%s\\n' \"$HERMES_HOME\" \"$1\" \"$2\" >> \"$FOUNDATION_TEST_RECORD\"\ncase \"$1:$2\" in\nconfig:get) printf '[]\\n' ;;\n*) exit 0 ;;\nesac\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(fake_bin.join("hermes"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let latest = "99.0.0";
    let (url, server) = serve(vec![
        format!(r#"{{"tag_name":"v{latest}"}}"#).into_bytes(),
        include_bytes!("../install.sh").to_vec(),
    ]);
    let base = format!("file://{}", release.display());
    let path = path_with_fake_bin(&fake_bin);
    let output = run_without_tty(&home, &url, &path, Some(&base));
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let command = stdout
        .lines()
        .find(|line| line.starts_with("HERMES_HOME="))
        .expect("real downloaded installer should print the manual command");
    let executed = Command::new("sh")
        .args(["-c", command])
        .env("HOME", &home)
        .env("FOUNDATION_TEST_RECORD", &record)
        .env("PATH", &path)
        .output()
        .unwrap();
    assert!(executed.status.success());
    assert!(fs::read_to_string(record)
        .unwrap()
        .lines()
        .any(|line| line == format!("{}\tconfig\tset", home.display())));
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].contains(&format!("/raw/v{latest}/install.sh")));
}
