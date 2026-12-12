use super::{
    super::{clients, core, repositories, schemes},
    decide,
};
use http::StatusCode;
use serde_json::Value;
use std::{io::Write, net::TcpListener, thread};

fn handle(mut stream: std::net::TcpStream, threshold: f64, timeout: u64, log: String) {
    let bridge = match clients::receive(&mut stream) {
        Ok(request) => request,
        Err(status) => {
            clients::error(&mut stream, status);
            return;
        }
    };
    let Ok(request) = serde_json::from_slice::<schemes::ApprovalRequest>(&bridge.body) else {
        clients::error(&mut stream, StatusCode::BAD_REQUEST);
        return;
    };
    let command = request
        .messages
        .iter()
        .find(|message| message.role == "user")
        .map(|message| message.content.as_str())
        .filter(|content| !content.trim().is_empty());
    let Some(command) = command else {
        clients::error(&mut stream, StatusCode::BAD_REQUEST);
        return;
    };
    let spec = schemes::Spec {
        input: schemes::Input::Text(command.to_string()),
        questions: vec![schemes::Question {
            instructions: core::INSTRUCTIONS.to_string(),
            name: "safety".to_string(),
            kind: schemes::QuestionKind::Predicate,
        }],
    };
    let decision = decide::communicate(&spec, timeout)
        .ok()
        .and_then(|(text, _)| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v.get("answers")?.get("safety")?.get("noul")?.as_f64());
    let (result, reason) = core::verdict(decision, threshold);
    let created = repositories::timestamp();
    repositories::append(
        &log,
        &core::redact(command),
        decision,
        result.as_str(),
        reason,
        created,
    );
    clients::respond(
        &mut stream,
        StatusCode::OK,
        &schemes::approval_response(result.as_str(), created),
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
        Ok(listener) => listener,
        Err(_) => {
            eprintln!("approval-bridge: cannot bind listener");
            return 1;
        }
    };
    let address = match listener.local_addr() {
        Ok(address) => address,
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
