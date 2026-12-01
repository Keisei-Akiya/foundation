use super::tree;
use serde::{Deserialize, Serialize};
use std::fs;
use unicode_width::UnicodeWidthStr;

const MAX_ITEMS: usize = 1000;
const MAX_TEXT: usize = 4096;
type ResultValue<T> = Result<T, (i32, String)>;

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
    participants: Vec<String>,
    events: Vec<Event>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    id: String,
    from: String,
    to: String,
    message: String,
}

pub(super) fn run(args: &[String]) -> ResultValue<(String, i32)> {
    if args.len() < 2 || args[0] != "sequence" {
        return Err(usage());
    }
    match args[1].as_str() {
        "create" if args.len() == 7 && args[3] == "--title" && args[5] == "--participant" => {
            create(
                &args[2],
                Document {
                    version: 1,
                    r#type: "sequence".into(),
                    title: args[4].clone(),
                    body: Body {
                        participants: vec![args[6].clone()],
                        events: vec![],
                    },
                },
            )
        }
        "participant-add" if args.len() == 4 => update(&args[2], |doc| {
            if doc.body.participants.contains(&args[3]) {
                return Err((1, format!("duplicate participant: {}", args[3])));
            }
            doc.body.participants.push(args[3].clone());
            Ok(())
        }),
        "participant-remove" if args.len() == 4 => update(&args[2], |doc| {
            let i = doc
                .body
                .participants
                .iter()
                .position(|p| p == &args[3])
                .ok_or((1, format!("unknown participant: {}", args[3])))?;
            if doc
                .body
                .events
                .iter()
                .any(|e| e.from == args[3] || e.to == args[3])
            {
                return Err((1, "participant is used by an event".into()));
            }
            doc.body.participants.remove(i);
            Ok(())
        }),
        "event-add" | "event-set"
            if args.len() == 10
                && args[3] == "--id"
                && args[5] == "--from"
                && args[7] == "--to"
                && args[9].starts_with("--message=") =>
        {
            let event = Event {
                id: args[4].clone(),
                from: args[6].clone(),
                to: args[8].clone(),
                message: args[9][10..].into(),
            };
            let add = args[1] == "event-add";
            update(&args[2], move |doc| {
                if add {
                    if doc.body.events.iter().any(|e| e.id == event.id) {
                        return Err((1, format!("duplicate event id: {}", event.id)));
                    }
                    doc.body.events.push(event.clone());
                } else {
                    let i = doc
                        .body
                        .events
                        .iter()
                        .position(|e| e.id == event.id)
                        .ok_or((1, format!("unknown event id: {}", event.id)))?;
                    doc.body.events[i] = event.clone();
                }
                Ok(())
            })
        }
        "event-remove" if args.len() == 4 => update(&args[2], |doc| {
            let n = doc.body.events.len();
            doc.body.events.retain(|e| e.id != args[3]);
            if n == doc.body.events.len() {
                Err((1, format!("unknown event id: {}", args[3])))
            } else {
                Ok(())
            }
        }),
        "render" if args.len() == 3 || (args.len() == 5 && args[3] == "--width") => {
            let width = if args.len() == 5 {
                args[4]
                    .parse::<usize>()
                    .ok()
                    .filter(|w| *w >= 8)
                    .ok_or_else(usage)?
            } else {
                80
            };
            tree::validate_id(&args[2])?;
            Ok((render(&read(&args[2])?, width), 0))
        }
        _ => Err(usage()),
    }
}
fn usage() -> (i32, String) {
    (2,"usage: foundation diagram sequence <create ID --title TITLE --participant NAME | participant-add ID NAME | participant-remove ID NAME | event-add ID --id ID --from NAME --to NAME --message=TEXT | event-set ID --id ID --from NAME --to NAME --message=TEXT | event-remove ID EVENT_ID | render ID [--width N]>".into())
}
fn create(id: &str, doc: Document) -> ResultValue<(String, i32)> {
    tree::validate_id(id)?;
    validate(&doc)?;
    let p = tree::path(id)?;
    if p.exists() {
        return Err((1, "diagram already exists".into()));
    }
    tree::atomic_write(&p, &doc)?;
    Ok((p.display().to_string(), 0))
}
fn update(
    id: &str,
    change: impl FnOnce(&mut Document) -> ResultValue<()>,
) -> ResultValue<(String, i32)> {
    tree::validate_id(id)?;
    let mut doc = read(id)?;
    change(&mut doc)?;
    validate(&doc)?;
    tree::atomic_write(&tree::path(id)?, &doc)?;
    Ok((String::new(), 0))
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
fn validate(d: &Document) -> ResultValue<()> {
    if d.version != 1 || d.r#type != "sequence" {
        return Err((1, "unknown diagram type or version".into()));
    }
    if d.title.trim().is_empty()
        || d.title.len() > MAX_TEXT
        || d.body.participants.is_empty()
        || d.body.participants.len() > MAX_ITEMS
        || d.body.events.len() > MAX_ITEMS
    {
        return Err((
            1,
            "required title/participant missing or item limit exceeded".into(),
        ));
    }
    for (i, p) in d.body.participants.iter().enumerate() {
        text("participant", p)?;
        if d.body.participants[..i].contains(p) {
            return Err((1, format!("duplicate participant: {p}")));
        }
    }
    for (i, e) in d.body.events.iter().enumerate() {
        text("event id", &e.id)?;
        text("message", &e.message)?;
        if d.body.events[..i].iter().any(|x| x.id == e.id) {
            return Err((1, format!("duplicate event id: {}", e.id)));
        }
        if !d.body.participants.contains(&e.from) || !d.body.participants.contains(&e.to) {
            return Err((1, "event references unknown participant".into()));
        }
        if e.from == e.to {
            return Err((1, "event participants must differ".into()));
        }
    }
    Ok(())
}
fn text(field: &str, s: &str) -> ResultValue<()> {
    if s.trim().is_empty()
        || s.len() > MAX_TEXT
        || s.chars().any(char::is_control)
        || s.contains(['✔', '⚠'])
    {
        Err((
            1,
            format!("invalid {field}: required printable text; do not use ✔ or ⚠"),
        ))
    } else {
        Ok(())
    }
}
fn render(d: &Document, width: usize) -> String {
    let width = width.max(8);
    let participants = d.body.participants.join(", ");
    let mut out = wrap(&format!("{}\nParticipants: {participants}", d.title), width);
    out.push('\n');
    for event in &d.body.events {
        let line = format!(
            "[{}] {} -> {}: {}",
            event.id, event.from, event.to, event.message
        );
        out.push_str(&wrap(&line, width));
        out.push('\n');
    }
    out
}

fn wrap(text: &str, width: usize) -> String {
    text.lines()
        .map(|paragraph| wrap_line(paragraph, width))
        .collect::<Vec<_>>()
        .join("\n")
}

fn wrap_line(text: &str, width: usize) -> String {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    for word in text.split_whitespace() {
        let word_width = UnicodeWidthStr::width(word);
        if used > 0 && used + 1 + word_width > width {
            lines.push(std::mem::take(&mut line));
            used = 0;
        }
        if used > 0 {
            line.push(' ');
            used += 1;
        }
        for c in word.chars() {
            let mut bytes = [0; 4];
            let char_width = UnicodeWidthStr::width(c.encode_utf8(&mut bytes));
            if used > 0 && used + char_width > width {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            line.push(c);
            used += char_width;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.join("\n")
}
