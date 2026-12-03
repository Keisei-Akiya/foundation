use super::tree;
use serde_json::Value;
use std::{fs, path::Path};

pub(super) fn run(args: &[String]) -> Result<(String, i32), (i32, String)> {
    match args {
        [] => list(true),
        [command] if command == "list" => list(false),
        [command, option, days] if command == "prune" && option == "--older-than-days" => {
            days.parse::<u64>()
                .ok()
                .filter(|days| *days > 0)
                .ok_or((2, "--older-than-days requires a positive integer".into()))?;
            prune()
        }
        _ => Err((
            2,
            "usage: foundation diagram [manage] list | prune --older-than-days N".into(),
        )),
    }
}

fn prune() -> Result<(String, i32), (i32, String)> {
    Err((
        1,
        "diagram pruning is disabled because safe deletion cannot be guaranteed; no files were removed".into(),
    ))
}

fn list(unanswered_only: bool) -> Result<(String, i32), (i32, String)> {
    let dir = diagrams_dir()?;
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(("[]".into(), 0)),
        Err(error) => return Err((1, format!("list diagrams: {error}"))),
    };
    let mut rows = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| (1, format!("read diagram entry: {e}")))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".json")
            || [".review.json", ".checklist.json", ".result.json"]
                .iter()
                .any(|suffix| name.ends_with(suffix))
        {
            continue;
        }
        let id = name.trim_end_matches(".json");
        if tree::validate_id(id).is_err() {
            continue;
        }
        let status = status(&dir, id);
        if unanswered_only && status != "unanswered" {
            continue;
        }
        rows.push(serde_json::json!({"id": id, "status": status}));
    }
    rows.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    serde_json::to_string(&rows)
        .map(|text| (text, 0))
        .map_err(|e| (1, e.to_string()))
}

fn diagrams_dir() -> Result<std::path::PathBuf, (i32, String)> {
    let home = std::env::var_os("HERMES_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".hermes")))
        .ok_or((1, "cannot determine Hermes home".into()))?;
    let mut dir = home;
    for component in ["plugin-data", "foundation", "diagrams"] {
        dir.push(component);
        match fs::symlink_metadata(&dir) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err((
                    1,
                    format!(
                        "diagram storage path component must not be a symlink: {}",
                        dir.display()
                    ),
                ));
            }
            Ok(meta) if !meta.is_dir() => {
                return Err((
                    1,
                    format!(
                        "diagram storage path component is not a directory: {}",
                        dir.display()
                    ),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => return Err((1, format!("inspect diagram storage path: {error}"))),
        }
    }
    Ok(dir)
}

fn status(dir: &Path, id: &str) -> &'static str {
    let path = dir.join(format!("{id}.json"));
    let Ok(meta) = fs::symlink_metadata(&path) else {
        return "unknown";
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return "unknown";
    }
    let Ok(doc_bytes) = fs::read(&path) else {
        return "unknown";
    };
    let Ok(doc) = serde_json::from_slice::<Value>(&doc_bytes) else {
        return "unknown";
    };
    if doc.get("version").and_then(Value::as_u64) != Some(1) {
        return "unknown";
    }
    let typ = doc.get("type").and_then(Value::as_str).unwrap_or("");
    if typ == "form" && !super::form::valid_document(&doc_bytes) {
        return "unknown";
    }
    let result = match typ {
        "tree" => dir.join(format!("{id}.review.json")),
        "checklist" => dir.join(format!("{id}.checklist.json")),
        "form" => dir.join(format!("{id}.result.json")),
        _ => return "unknown",
    };
    let meta = match fs::symlink_metadata(&result) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return "unanswered",
        Err(_) => return "unknown",
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return "unknown";
    }
    let Ok(result_bytes) = fs::read(result) else {
        return "unknown";
    };
    if typ == "form" {
        return match super::form::management_answered(&doc_bytes, &result_bytes) {
            Some(true) => "answered",
            Some(false) => "unanswered",
            None => "corrupt",
        };
    }
    match fully_answered(&doc_bytes, &result_bytes) {
        Some(true) => "answered",
        Some(false) => "unanswered",
        None => "corrupt",
    }
}

fn fully_answered(diagram: &[u8], answer: &[u8]) -> Option<bool> {
    let doc: Value = serde_json::from_slice(diagram).ok()?;
    let result: Value = serde_json::from_slice(answer).ok()?;
    if result.get("version")?.as_u64()? != 1 {
        return Some(false);
    }
    if result.as_object()?.len() != 2 {
        return Some(false);
    }
    let doc_type = doc.get("type")?.as_str()?;
    let expected_answer_field = match doc_type {
        "tree" => "marks",
        "checklist" => "checks",
        _ => return Some(false),
    };
    if result.get(expected_answer_field).is_none() {
        return Some(false);
    }
    let (items, answers, answer_field) = match doc_type {
        "tree" => (
            doc.get("body")?.get("nodes")?.as_array()?,
            result.get("marks")?.as_object()?,
            "tree",
        ),
        "checklist" => (
            doc.get("body")?.get("items")?.as_array()?,
            result.get("checks")?.as_object()?,
            "checklist",
        ),
        _ => return Some(false),
    };
    let ids: Option<Vec<&str>> = items.iter().map(|item| item.get("id")?.as_str()).collect();
    let ids = ids?;
    if ids.is_empty() || ids.iter().any(|id| !answers.contains_key(*id)) {
        return Some(false);
    }
    let valid_answers = match answer_field {
        "tree" => answers.values().all(|value| {
            value
                .as_str()
                .is_some_and(|mark| ["agree", "object", "hold"].contains(&mark))
        }),
        "checklist" => answers.values().all(Value::is_boolean),
        _ => false,
    };
    Some(
        valid_answers
            && answers.len() == ids.len()
            && ids.iter().all(|id| answers.contains_key(*id)),
    )
}
