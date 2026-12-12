use super::schemes::Target;
use http::StatusCode;
use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

const MS_TOKEN_RESOURCE: &str = "https://cognitiveservices.azure.com";
const MAX_BODY: usize = 1024 * 1024;

pub struct BridgeRequest {
    pub body: Vec<u8>,
}

pub fn receive(stream: &mut TcpStream) -> Result<BridgeRequest, StatusCode> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let mut split = None;
    while split.is_none() && raw.len() <= 16384 {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return Err(StatusCode::BAD_REQUEST),
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                split = raw.windows(4).position(|w| w == b"\r\n\r\n");
            }
        }
    }
    let Some(pos) = split else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let headers = String::from_utf8_lossy(&raw[..pos]);
    let mut lines = headers.lines();
    let mut parts = lines.next().unwrap_or_default().split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();
    if path != "/chat/completions" {
        return Err(StatusCode::NOT_FOUND);
    }
    if method != "POST" {
        return Err(StatusCode::METHOD_NOT_ALLOWED);
    }
    let length = lines.find_map(|line| {
        line.to_ascii_lowercase()
            .strip_prefix("content-length:")
            .and_then(|n| n.trim().parse::<usize>().ok())
    });
    let Some(length) = length.filter(|n| *n > 0 && *n <= MAX_BODY) else {
        return Err(StatusCode::BAD_REQUEST);
    };
    let mut body = raw[pos + 4..].to_vec();
    while body.len() < length {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return Err(StatusCode::BAD_REQUEST),
            Ok(n) => body.extend_from_slice(&buf[..n]),
        }
    }
    body.truncate(length);
    Ok(BridgeRequest { body })
}

pub fn respond<T: serde::Serialize>(stream: &mut TcpStream, status: StatusCode, body: &T) {
    let text = serde_json::to_string(body).unwrap_or_else(|_| "{}".to_string());
    let status_line = format!(
        "{} {}",
        status.as_u16(),
        status.canonical_reason().unwrap_or("Unknown Status")
    );
    let _ = write!(stream, "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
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

pub fn error(stream: &mut TcpStream, status: StatusCode) {
    respond(
        stream,
        status,
        &serde_json::json!({"error":"invalid request"}),
    );
}

pub fn send(t: &Target, timeout: u64) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(timeout)))
        .build()
        .into();
    let body = serde_json::to_string(&t.body).map_err(|e| e.to_string())?;
    let mut resp = agent
        .post(&t.url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .header(t.auth_header.0, &t.auth_header.1)
        .send(body)
        .map_err(|e| format!("request failed: {}", scrub(&e.to_string(), t)))?;
    let status = resp.status();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("cannot read response: {e}"))?;
    if status.is_success() {
        Ok(text)
    } else {
        Err(format!("HTTP {}: {}", status.as_u16(), scrub(&text, t)))
    }
}

fn scrub(text: &str, t: &Target) -> String {
    let secret = t.auth_header.1.trim_start_matches("Bearer ");
    if secret.is_empty() {
        text.to_string()
    } else {
        text.replace(secret, "[REDACTED]")
    }
}

pub fn az_entra_token() -> Result<String, String> {
    let out = std::process::Command::new("az")
        .args([
            "account",
            "get-access-token",
            "--resource",
            MS_TOKEN_RESOURCE,
            "--query",
            "accessToken",
            "-o",
            "tsv",
        ])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("AZURE_ENTRA_TOKEN is not set and az could not run: {e}"))?;
    let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || token.is_empty() {
        return Err(
            "AZURE_ENTRA_TOKEN is not set and `az account get-access-token` failed (az login?)"
                .into(),
        );
    }
    Ok(token)
}
