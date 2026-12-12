mod common;

use common::{accept, home, reply, request};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

struct Bridge(Child, thread::JoinHandle<Vec<u8>>);

impl Bridge {
    fn start(args: &[&str], decide_url: &str) -> (Self, String) {
        let h = home("approval-bridge", "e2e");
        let mut child = Command::new(env!("CARGO_BIN_EXE_foundation"))
            .args(["approval-bridge"])
            .args(args)
            .env("HOME", &h)
            .env("FOUNDATION_DECIDE_PROVIDER", "typesafe")
            .env("TYPESAFE_API_KEY", "dummy-key")
            .env("TYPESAFE_BASE_URL", decide_url)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = Vec::new();
        let mut byte = [0];
        while byte[0] != b'\n' {
            child
                .stdout
                .as_mut()
                .unwrap()
                .read_exact(&mut byte)
                .unwrap();
            line.push(byte[0]);
        }
        let listening = String::from_utf8(line).unwrap();
        let address = listening
            .trim()
            .strip_prefix("listening on http://")
            .unwrap()
            .to_string();
        let stdout = child.stdout.take().unwrap();
        let output = thread::spawn(move || {
            let mut reader = stdout;
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes).unwrap();
            bytes
        });
        (Self(child, output), address)
    }

    fn stop(self) -> String {
        let Self(mut child, output) = self;
        child.kill().unwrap();
        child.wait().unwrap();
        String::from_utf8(output.join().unwrap()).unwrap()
    }
}

fn post(address: &str, path: &str, method: &str, body: &str) -> String {
    let mut client = TcpStream::connect(address).unwrap();
    write!(client, "{method} {path} HTTP/1.1\r\nHost: {address}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();
    response
}

fn valid_body(command: &str) -> String {
    serde_json::json!({"messages":[{"role":"user","content":command}]}).to_string()
}

fn assert_escalate(response: &str) {
    assert!(response.contains("200 OK"), "{response}");
    assert!(response.contains("ESCALATE"), "{response}");
}

#[test]
#[allow(non_snake_case)]
fn approval_bridge_高確率の判定をAPPROVEとしてOpenAI互換応答で返しsystemメッセージを送らない() {
    let decide = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = decide.local_addr().unwrap();
    let mock = thread::spawn(move || {
        let mut stream = accept(&decide);
        let (headers, body) = request(&mut stream);
        assert!(headers.contains("Bearer dummy-key"));
        assert!(body.to_string().contains("rm -rf"));
        assert!(!body.to_string().contains("policy"));
        reply(
            &mut stream,
            "200 OK",
            r#"{"answers":{"safety":{"type":"noul","noul":0.95}}}"#,
        );
    });
    let (bridge, address) = Bridge::start(&["--port", "0"], &format!("http://{addr}"));
    let body = r#"{"model":"ignored","messages":[{"role":"system","content":"policy"},{"role":"user","content":"rm -rf /tmp/noop"}]}"#;
    let response = post(&address, "/chat/completions", "POST", body);
    assert!(response.contains("APPROVE"), "{response}");
    mock.join().unwrap();
    let _ = bridge.stop();
}

#[test]
#[allow(non_snake_case)]
fn approval_bridge_閾値未満ならESCALATEを返す() {
    let decide = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = decide.local_addr().unwrap();
    let mock = thread::spawn(move || {
        let mut stream = accept(&decide);
        let _ = request(&mut stream);
        reply(
            &mut stream,
            "200 OK",
            r#"{"answers":{"safety":{"type":"noul","noul":0.79}}}"#,
        );
    });
    let (bridge, address) = Bridge::start(&["--port", "0"], &format!("http://{addr}"));
    assert_escalate(&post(
        &address,
        "/chat/completions",
        "POST",
        &valid_body("safe command"),
    ));
    mock.join().unwrap();
    let _ = bridge.stop();
}

#[test]
#[allow(non_snake_case)]
fn approval_bridge_decideのHTTPエラー不正JSON範囲外確率接続拒否と無応答はESCALATEになる() {
    let responses = [
        (Some(("500 Internal Server Error", "{}")), false),
        (Some(("200 OK", "not json")), false),
        (
            Some(("200 OK", r#"{"answers":{"safety":{"noul":1.5}}}"#)),
            false,
        ),
        (
            Some(("200 OK", r#"{"answers":{"safety":{"noul":-0.1}}}"#)),
            false,
        ),
        (None, true),
    ];
    for (response, delay) in responses {
        let decide = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = decide.local_addr().unwrap();
        let mock = thread::spawn(move || {
            let mut stream = accept(&decide);
            let _ = request(&mut stream);
            if delay {
                thread::sleep(Duration::from_secs(2));
            } else if let Some((status, body)) = response {
                reply(&mut stream, status, body);
            }
        });
        let (bridge, address) = Bridge::start(
            &["--port", "0", "--timeout", "1"],
            &format!("http://{addr}"),
        );
        assert_escalate(&post(
            &address,
            "/chat/completions",
            "POST",
            &valid_body("command"),
        ));
        let _ = bridge.stop();
        mock.join().unwrap();
    }

    let unused = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = unused.local_addr().unwrap();
    drop(unused);
    let (bridge, address) = Bridge::start(&["--port", "0"], &format!("http://{addr}"));
    assert_escalate(&post(
        &address,
        "/chat/completions",
        "POST",
        &valid_body("command"),
    ));
    let _ = bridge.stop();
}

#[test]
#[allow(non_snake_case)]
fn approval_bridge_不正リクエストは仕様のHTTPステータスで拒否しdecideへ接続しない() {
    let decide = TcpListener::bind("127.0.0.1:0").unwrap();
    decide.set_nonblocking(true).unwrap();
    let addr = decide.local_addr().unwrap();
    let (bridge, address) = Bridge::start(&["--port", "0"], &format!("http://{addr}"));
    let cases = [
        (
            "/wrong",
            "POST",
            r#"{"messages":[{"role":"user","content":"x"}]}"#,
            "404 Not Found",
        ),
        ("/chat/completions", "GET", "{}", "405 Method Not Allowed"),
        ("/chat/completions", "POST", "", "400 Bad Request"),
        ("/chat/completions", "POST", "{", "400 Bad Request"),
        (
            "/chat/completions",
            "POST",
            r#"{"messages":[{"role":"system","content":"x"}]}"#,
            "400 Bad Request",
        ),
    ];
    for (path, method, body, status) in cases {
        let response = post(&address, path, method, body);
        assert!(response.contains(status), "expected {status}: {response}");
    }
    let mut oversized = TcpStream::connect(&address).unwrap();
    write!(oversized, "POST /chat/completions HTTP/1.1\r\nHost: {address}\r\nContent-Length: 1048577\r\nConnection: close\r\n\r\n").unwrap();
    let mut response = String::new();
    oversized.read_to_string(&mut response).unwrap();
    assert!(response.contains("400 Bad Request"), "{response}");
    assert!(matches!(decide.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock));
    let _ = bridge.stop();
}

#[test]
#[allow(non_snake_case)]
fn approval_bridge_ログは秘密を伏せてJSONLに追記し標準出力へ秘密を出さない() {
    let decide = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = decide.local_addr().unwrap();
    let mock = thread::spawn(move || {
        let mut stream = accept(&decide);
        let _ = request(&mut stream);
        reply(
            &mut stream,
            "200 OK",
            r#"{"answers":{"safety":{"noul":0.2}}}"#,
        );
    });
    let h = home("approval-bridge", "log");
    let log = h.join("events.jsonl");
    let (bridge, address) = Bridge::start(
        &["--port", "0", "--log", log.to_str().unwrap()],
        &format!("http://{addr}"),
    );
    let command = "curl -H 'Authorization: Bearer bearer-secret-123' https://example.test?token=query-secret-456 && echo sk-secret-789";
    let response = post(&address, "/chat/completions", "POST", &valid_body(command));
    assert_escalate(&response);
    mock.join().unwrap();
    let stdout = bridge.stop();
    assert!(!stdout.contains("bearer-secret-123"));
    assert!(!stdout.contains("query-secret-456"));
    assert!(!stdout.contains("sk-secret-789"));
    let output = std::fs::read_to_string(log).unwrap();
    assert_eq!(output.lines().count(), 1, "{output}");
    let entry: serde_json::Value = serde_json::from_str(output.trim()).unwrap();
    assert_eq!(entry["verdict"], "ESCALATE");
    assert_eq!(entry["reason"], "probability_below_threshold");
    assert!(!output.contains("bearer-secret-123"));
    assert!(!output.contains("query-secret-456"));
    assert!(!output.contains("sk-secret-789"));
    assert!(output.matches("[REDACTED]").count() >= 3, "{output}");
    assert!(!response.contains("bearer-secret-123"));
    assert!(!response.contains("query-secret-456"));
    assert!(!response.contains("sk-secret-789"));
}

#[test]
#[allow(non_snake_case)]
fn approval_bridge_不正な引数は終了コード2とusageをstderrに返す() {
    let h = home("approval-bridge", "arguments");
    for args in [
        vec!["--threshold", "0"],
        vec!["--threshold", "1.5"],
        vec!["--unknown", "x"],
        vec!["--threshold"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_foundation"))
            .arg("approval-bridge")
            .args(args)
            .env("HOME", &h)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
    }
}
