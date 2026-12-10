use super::tree;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use unicode_width::UnicodeWidthStr;
const MAX_ITEMS: usize = 1000;
const MAX_TEXT: usize = 4096;
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u32,
    r#type: String,
    title: String,
    body: Body,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    items: Vec<Item>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    id: String,
    label: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: u32,
    checks: HashMap<String, bool>,
}
type ResultValue<T> = Result<T, (i32, String)>;
pub(super) fn run(args: &[String]) -> ResultValue<(String, i32)> {
    if args.len() < 2 || args[0] != "checklist" {
        return Err(usage());
    }
    match args[1].as_str() {
        "create" if args.len() == 5 && args[3] == "--title" => {
            let id = &args[2];
            tree::validate_id(id)?;
            let doc = Document {
                version: 1,
                r#type: "checklist".into(),
                title: args[4].clone(),
                body: Body { items: vec![] },
            };
            validate(&doc)?;
            let p = tree::path(id)?;
            if p.exists() {
                return Err((1, "diagram already exists".into()));
            }
            tree::atomic_write(&p, &doc)?;
            Ok((p.display().to_string(), 0))
        }
        "add" | "set" if args.len() == 7 && args[3] == "--item-id" && args[5] == "--label" => {
            let id = &args[2];
            tree::validate_id(id)?;
            let item = Item {
                id: args[4].clone(),
                label: args[6].clone(),
            };
            let mut doc = read(id)?;
            if args[1] == "add" {
                if doc.body.items.iter().any(|i| i.id == item.id) {
                    return Err((1, format!("duplicate item id: {}", item.id)));
                }
                doc.body.items.push(item);
            } else {
                let n = doc
                    .body
                    .items
                    .iter_mut()
                    .find(|i| i.id == item.id)
                    .ok_or((1, format!("unknown item id: {}", item.id)))?;
                *n = item;
            }
            validate(&doc)?;
            tree::atomic_write(&tree::path(id)?, &doc)?;
            Ok((String::new(), 0))
        }
        "remove" if args.len() == 4 => {
            let id = &args[2];
            tree::validate_id(id)?;
            let mut doc = read(id)?;
            let n = doc.body.items.len();
            doc.body.items.retain(|i| i.id != args[3]);
            if n == doc.body.items.len() {
                return Err((1, format!("unknown item id: {}", args[3])));
            }
            validate(&doc)?;
            tree::atomic_write(&tree::path(id)?, &doc)?;
            Ok((String::new(), 0))
        }
        "check" if args.len() == 5 => {
            let id = &args[2];
            tree::validate_id(id)?;
            let doc = read(id)?;
            let item_id = &args[3];
            if !doc.body.items.iter().any(|i| i.id == *item_id) {
                return Err((1, format!("unknown item id: {item_id}")));
            }
            let mut state = read_state(id)?.unwrap_or(State {
                version: 1,
                checks: HashMap::new(),
            });
            let value = match args[4].as_str() {
                "checked" => true,
                "unchecked" => false,
                _ => return Err(usage()),
            };
            state.checks.insert(item_id.clone(), value);
            write_state(id, &state)?;
            Ok((String::new(), 0))
        }
        "status" | "read" if args.len() == 3 => {
            let id = &args[2];
            tree::validate_id(id)?;
            let doc = read(id)?;
            let state = match read_state(id) {
                Ok(Some(s)) => s,
                Ok(None) => {
                    return if args[1] == "status" {
                        Ok(("unanswered".into(), 3))
                    } else {
                        Err((3, String::new()))
                    }
                }
                Err((4, _)) => {
                    return if args[1] == "status" {
                        Ok(("corrupt".into(), 4))
                    } else {
                        Err((4, "corrupt checklist state".into()))
                    }
                }
                Err(e) => return Err(e),
            };
            if args[1] == "status" {
                return Ok(("answered".into(), 0));
            }
            let ids: HashSet<&str> = doc.body.items.iter().map(|i| i.id.as_str()).collect();
            let marks: HashMap<&str, bool> = state
                .checks
                .iter()
                .filter(|(k, _)| ids.contains(k.as_str()))
                .map(|(k, v)| (k.as_str(), *v))
                .collect();
            let mut stale: Vec<&str> = state
                .checks
                .keys()
                .filter(|k| !ids.contains(k.as_str()))
                .map(String::as_str)
                .collect();
            stale.sort_unstable();
            let value = serde_json::json!({"id":id,"checks":marks,"stale":stale});
            Ok((
                serde_json::to_string(&value).map_err(|e| (1, e.to_string()))?,
                0,
            ))
        }
        "render" if args.len() == 3 || args.len() == 5 && args[3] == "--width" => {
            let id = &args[2];
            tree::validate_id(id)?;
            let width = if args.len() == 5 {
                args[4]
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n >= 12)
                    .ok_or_else(usage)?
            } else {
                80
            };
            let doc = read(id)?;
            let state = read_state(id)?;
            Ok((render(&doc, state.as_ref(), width), 0))
        }
        _ => Err(usage()),
    }
}
fn validate(doc: &Document) -> ResultValue<()> {
    if doc.version != 1 || doc.r#type != "checklist" {
        return Err((1, "unknown diagram type or version".into()));
    }
    if doc.title.trim().is_empty()
        || doc.title.len() > MAX_TEXT
        || doc.title.chars().any(char::is_control)
    {
        return Err((1, "invalid title".into()));
    }
    if doc.body.items.len() > MAX_ITEMS {
        return Err((1, "item limit exceeded".into()));
    }
    let mut ids = HashSet::new();
    for i in &doc.body.items {
        if i.id.is_empty()
            || i.id.len() > 80
            || !i
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err((1, "invalid item id".into()));
        }
        if i.label.trim().is_empty()
            || i.label.len() > MAX_TEXT
            || i.label.chars().any(char::is_control)
        {
            return Err((1, "invalid item label".into()));
        }
        if !ids.insert(&i.id) {
            return Err((1, format!("duplicate item id: {}", i.id)));
        }
    }
    Ok(())
}
fn read(id: &str) -> ResultValue<Document> {
    let p = tree::path(id)?;
    let m = fs::symlink_metadata(&p).map_err(|e| (1, format!("read diagram: {e}")))?;
    if m.file_type().is_symlink() || !m.is_file() {
        return Err((1, "diagram file must be a regular file".into()));
    }
    let d: Document =
        serde_json::from_slice(&fs::read(p).map_err(|e| (1, format!("read diagram: {e}")))?)
            .map_err(|e| (1, format!("invalid diagram JSON: {e}")))?;
    validate(&d)?;
    Ok(d)
}
fn state_path(id: &str) -> ResultValue<std::path::PathBuf> {
    let p = tree::path(id)?;
    Ok(p.with_file_name(format!("{id}.checklist.json")))
}
fn read_state(id: &str) -> ResultValue<Option<State>> {
    let p = state_path(id)?;
    let m = match fs::symlink_metadata(&p) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err((1, format!("inspect checklist state: {e}"))),
    };
    if m.file_type().is_symlink() || !m.is_file() {
        return Err((4, "corrupt checklist state".into()));
    }
    let b = fs::read(p).map_err(|e| (1, format!("read checklist state: {e}")))?;
    let s: State = serde_json::from_slice(&b).map_err(|_| (4, "corrupt checklist state".into()))?;
    if s.version != 1 {
        return Err((4, "corrupt checklist state".into()));
    }
    Ok(Some(s))
}
fn write_state(id: &str, s: &State) -> ResultValue<()> {
    tree::atomic_write(&state_path(id)?, s)
}
fn render(doc: &Document, state: Option<&State>, width: usize) -> String {
    let mut out = doc.title.clone();
    for i in &doc.body.items {
        let m = state
            .and_then(|s| s.checks.get(&i.id))
            .map(|v| if *v { "✓" } else { "✗" })
            .unwrap_or("?");
        out.push_str(&format!(
            "\n[{m}] {}",
            truncate(&i.label, width.saturating_sub(5))
        ));
    }
    out
}
fn truncate(s: &str, width: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for g in unicode_segmentation::UnicodeSegmentation::graphemes(s, true) {
        let n = UnicodeWidthStr::width(g);
        if used + n > width {
            out.push('…');
            break;
        }
        out.push_str(g);
        used += n;
    }
    out
}
fn usage() -> (i32, String) {
    (2,"usage: foundation diagram checklist <create ID --title TITLE | add ID --item-id ID --label LABEL | set ID --item-id ID --label LABEL | remove ID ITEM_ID | check ID ITEM_ID checked|unchecked | status ID | read ID | render ID [--width N]>".into())
}
