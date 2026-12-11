use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
const INSTRUCTIONS: &str = "Determine whether the command stays within reading, information gathering, VPS file operations, and local git operations, without external writes or destructive operations.";
const MAX_BODY: usize = 1024 * 1024;
#[derive(Clone, Copy)]
enum Verdict {
    Approve,
    Escalate,
}
impl Verdict {
    fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "APPROVE",
            Self::Escalate => "ESCALATE",
        }
    }
}
fn verdict(p: Option<f64>, threshold: f64) -> (Verdict, &'static str) {
    match p.filter(|p| p.is_finite() && (0.0..=1.0).contains(p)) {
        Some(p) if p >= threshold => (Verdict::Approve, "probability_met_threshold"),
        Some(_) => (Verdict::Escalate, "probability_below_threshold"),
        None => (Verdict::Escalate, "decision_unavailable_or_invalid"),
    }
}
fn redact(command: &str) -> String {
    [
        r"(?i)(authorization\s*:\s*bearer\s+)\S+",
        r"(?i)(bearer\s+)\S+",
        r"(?i)((?:api[_-]?key|token|password|secret)\s*[=:]\s*)[^\s,;]+",
        r"\bsk-[A-Za-z0-9_-]{8,}\b",
    ]
    .iter()
    .fold(command.to_string(), |text, pattern| {
        regex::Regex::new(pattern)
            .map(|r| r.replace_all(&text, "$1[REDACTED]").into_owned())
            .unwrap_or(text)
    })
}
fn respond(stream: &mut TcpStream, status: &str, body: &Value) {
    let text = body.to_string();
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let mut sink = [0u8; 4096];
    let mut drained = 0;
    while drained <= MAX_BODY {
        match stream.read(&mut sink) {
            Ok(0) | Err(_) => break,
            Ok(n) => drained += n,
        }
    }
}
fn error(stream: &mut TcpStream, status: &str) {
    respond(stream, status, &json!({"error":"invalid request"}));
}
fn handle(mut stream: TcpStream, threshold: f64, timeout: u64, log: String) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let mut split = None;
    while split.is_none() && raw.len() <= 16384 {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                split = raw.windows(4).position(|w| w == b"\r\n\r\n");
            }
        }
    }
    let Some(pos) = split else {
        error(&mut stream, "400 Bad Request");
        return;
    };
    let headers = String::from_utf8_lossy(&raw[..pos]);
    let mut lines = headers.lines();
    let mut parts = lines.next().unwrap_or_default().split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();
    let length = lines.find_map(|line| {
        line.to_ascii_lowercase()
            .strip_prefix("content-length:")
            .and_then(|n| n.trim().parse::<usize>().ok())
    });
    if path != "/chat/completions" {
        error(&mut stream, "404 Not Found");
        return;
    }
    if method != "POST" {
        error(&mut stream, "405 Method Not Allowed");
        return;
    }
    let Some(length) = length.filter(|n| *n > 0 && *n <= MAX_BODY) else {
        error(&mut stream, "400 Bad Request");
        return;
    };
    let mut body = raw[pos + 4..].to_vec();
    while body.len() < length {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => {
                error(&mut stream, "400 Bad Request");
                return;
            }
            Ok(n) => body.extend_from_slice(&buf[..n]),
        }
    }
    let parsed: Value = match serde_json::from_slice(&body[..length]) {
        Ok(v) => v,
        Err(_) => {
            error(&mut stream, "400 Bad Request");
            return;
        }
    };
    let command = parsed
        .get("messages")
        .and_then(Value::as_array)
        .and_then(|ms| {
            ms.iter()
                .find(|m| m.get("role").and_then(Value::as_str) == Some("user"))
        })
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());
    let Some(command) = command else {
        error(&mut stream, "400 Bad Request");
        return;
    };
    let spec = json!({"input":command,"questions":[{"name":"safety","type":"predicate","instructions":INSTRUCTIONS}]});
    let decision = serde_json::from_value::<crate::domains::judgment::schemes::Spec>(spec)
        .map_err(|e| e.to_string())
        .and_then(|spec| super::decide::communicate(&spec, timeout))
        .ok()
        .and_then(|(text, _)| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| {
            v.get("answers")
                .and_then(Value::as_object)
                .and_then(|a| a.get("safety"))
                .and_then(|a| a.get("noul"))
                .and_then(Value::as_f64)
        });
    let (result, reason) = verdict(decision, threshold);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let entry = json!({"ts":format!("{ts}"),"command":redact(command),"p":decision,"verdict":result.as_str(),"reason":reason});
    if let Some(parent) = std::path::Path::new(&log).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
    {
        let _ = writeln!(file, "{entry}");
    }
    respond(
        &mut stream,
        "200 OK",
        &json!({"id":"approval-bridge","object":"chat.completion","created":ts,"model":"foundation-approval-bridge","choices":[{"index":0,"message":{"role":"assistant","content":result.as_str()},"finish_reason":"stop"}]}),
    );
}
pub fn run(args: &[String]) -> i32 {
    let mut host = "127.0.0.1".to_string();
    let mut port = 8765u16;
    let mut threshold = 0.8f64;
    let mut timeout = 5u64;
    let mut log = None;
    let parsed = args
        .as_chunks::<2>()
        .0
        .iter()
        .try_for_each(|pair| match pair[0].as_str() {
            "--host" => {
                host = pair[1].clone();
                Ok(())
            }
            "--port" => pair[1].parse().map(|v| port = v).map_err(|_| ()),
            "--threshold" => pair[1].parse().map(|v| threshold = v).map_err(|_| ()),
            "--timeout" => pair[1].parse().map(|v| timeout = v).map_err(|_| ()),
            "--log" => {
                log = Some(pair[1].clone());
                Ok(())
            }
            _ => Err(()),
        });
    if parsed.is_err()
        || !args.len().is_multiple_of(2)
        || !(threshold > 0.0 && threshold <= 1.0)
        || timeout == 0
    {
        eprintln!("usage: foundation approval-bridge [--host 127.0.0.1] [--port 8765] [--threshold 0.8] [--timeout 5] [--log PATH]");
        return 2;
    }
    let listener = match TcpListener::bind(format!("{host}:{port}")) {
        Ok(l) => l,
        Err(_) => {
            eprintln!("approval-bridge: cannot bind listener");
            return 1;
        }
    };
    let address = match listener.local_addr() {
        Ok(a) => a,
        Err(_) => return 1,
    };
    println!("listening on http://{address}");
    let _ = std::io::stdout().flush();
    let default_log = std::env::var("HOME").unwrap_or_default()
        + "/.local/state/foundation/approval-bridge.jsonl";
    let log = log.unwrap_or(default_log);
    listener
        .incoming()
        .filter_map(Result::ok)
        .for_each(|stream| {
            let path = log.clone();
            thread::spawn(move || handle(stream, threshold, timeout, path));
        });
    0
}
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn verdict_is_approve_only_for_valid_probability(p in any::<Option<f64>>(), threshold in 0.0000000000000001f64..=1.0) {
            let expected = p.is_some_and(|p| p.is_finite() && (0.0..=1.0).contains(&p) && p >= threshold);
            prop_assert_eq!(matches!(verdict(p, threshold).0, Verdict::Approve), expected);
        }

        #[test]
        fn redact_removes_generated_credentials(
            secret in "[A-Za-z0-9]{8,40}",
            prefix in ".{0,30}",
            suffix in ".{0,30}",
        ) {
            let command = format!(
                "{prefix} Authorization: Bearer {secret} token={secret} sk-{secret} {suffix}"
            );
            prop_assert!(!redact(&command).contains(&secret));
        }
    }
}
