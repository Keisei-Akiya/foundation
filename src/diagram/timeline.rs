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
    events: Vec<Event>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    id: String,
    date: String,
    label: String,
}
pub(super) fn run(args: &[String]) -> ResultValue<(String, i32)> {
    if args.len() < 2 || args[0] != "timeline" {
        return Err(usage());
    }
    match args[1].as_str() {
        "create" if args.len() == 5 && args[3] == "--title" => create(
            &args[2],
            Document {
                version: 1,
                r#type: "timeline".into(),
                title: args[4].clone(),
                body: Body { events: vec![] },
            },
        ),
        "event-add" | "event-set"
            if args.len() == 8
                && args[3] == "--id"
                && args[5] == "--date"
                && args[7].starts_with("--label=") =>
        {
            let e = Event {
                id: args[4].clone(),
                date: args[6].clone(),
                label: args[7][8..].into(),
            };
            let add = args[1] == "event-add";
            update(&args[2], move |d| {
                if add {
                    if d.body.events.iter().any(|x| x.id == e.id) {
                        return Err((1, format!("duplicate event id: {}", e.id)));
                    }
                    d.body.events.push(e.clone());
                } else {
                    let i = d
                        .body
                        .events
                        .iter()
                        .position(|x| x.id == e.id)
                        .ok_or((1, format!("unknown event id: {}", e.id)))?;
                    d.body.events[i] = e.clone()
                }
                d.body
                    .events
                    .sort_by(|a, b| a.date.cmp(&b.date).then(a.id.cmp(&b.id)));
                Ok(())
            })
        }
        "event-remove" if args.len() == 4 => update(&args[2], |d| {
            let n = d.body.events.len();
            d.body.events.retain(|e| e.id != args[3]);
            if n == d.body.events.len() {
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
    (2,"usage: foundation diagram timeline <create ID --title TITLE | event-add ID --id ID --date DATE --label=TEXT | event-set ID --id ID --date DATE --label=TEXT | event-remove ID EVENT_ID | render ID [--width N]>".into())
}
fn create(id: &str, d: Document) -> ResultValue<(String, i32)> {
    tree::validate_id(id)?;
    validate(&d)?;
    let p = tree::path(id)?;
    if p.exists() {
        return Err((1, "diagram already exists".into()));
    }
    tree::atomic_write(&p, &d)?;
    Ok((p.display().to_string(), 0))
}
fn update(
    id: &str,
    f: impl FnOnce(&mut Document) -> ResultValue<()>,
) -> ResultValue<(String, i32)> {
    tree::validate_id(id)?;
    let mut d = read(id)?;
    f(&mut d)?;
    validate(&d)?;
    tree::atomic_write(&tree::path(id)?, &d)?;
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
    if d.version != 1 || d.r#type != "timeline" {
        return Err((1, "unknown diagram type or version".into()));
    }
    if d.title.trim().is_empty() || d.title.len() > MAX_TEXT || d.body.events.len() > MAX_ITEMS {
        return Err((1, "required title missing or item limit exceeded".into()));
    }
    for (i, e) in d.body.events.iter().enumerate() {
        text("event id", &e.id)?;
        text("date", &e.date)?;
        text("label", &e.label)?;
        if d.body.events[..i].iter().any(|x| x.id == e.id) {
            return Err((1, format!("duplicate event id: {}", e.id)));
        }
        if i > 0 && d.body.events[i - 1].date > e.date {
            return Err((1, "timeline events must be ordered by date".into()));
        }
    }
    Ok(())
}
fn text(k: &str, s: &str) -> ResultValue<()> {
    if s.trim().is_empty()
        || s.len() > MAX_TEXT
        || s.chars().any(char::is_control)
        || s.contains(['✔', '⚠'])
    {
        Err((
            1,
            format!("invalid {k}: required printable text; do not use ✔ or ⚠"),
        ))
    } else {
        Ok(())
    }
}
fn render(d: &Document, width: usize) -> String {
    let w = width.max(8);
    let datew = d
        .body
        .events
        .iter()
        .map(|e| UnicodeWidthStr::width(e.date.as_str()))
        .max()
        .unwrap_or(4)
        .min(w / 2)
        .max(4);
    let mut out = format!("{}\n", d.title);
    let rule = format!(
        "{}+{}\n",
        "-".repeat(datew + 2),
        "-".repeat(w.saturating_sub(datew + 3))
    );
    for e in &d.body.events {
        let date = fit(&e.date, datew);
        let remain = w.saturating_sub(datew + 5).max(1);
        out.push_str(&format!("{date} | {}\n", wrap(&e.label, remain)));
        out.push_str(&rule)
    }
    out
}
fn fit(s: &str, w: usize) -> String {
    let mut o = String::new();
    let mut n = 0;
    for c in s.chars() {
        let mut b = [0; 4];
        let cw = UnicodeWidthStr::width(c.encode_utf8(&mut b));
        if n + cw > w {
            break;
        }
        o.push(c);
        n += cw
    }
    o + &" ".repeat(w - n)
}
fn wrap(s: &str, width: usize) -> String {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut n = 0;
    for word in s.split_whitespace() {
        let ww = UnicodeWidthStr::width(word);
        if n > 0 && n + 1 + ww > width {
            lines.push(line);
            line = String::new();
            n = 0
        }
        if n > 0 {
            line.push(' ');
            n += 1
        }
        if ww > width {
            let mut part = String::new();
            let mut pn = 0;
            for c in word.chars() {
                let mut b = [0; 4];
                let cw = UnicodeWidthStr::width(c.encode_utf8(&mut b));
                if pn + cw > width {
                    lines.push(part);
                    part = String::new();
                    pn = 0
                }
                part.push(c);
                pn += cw
            }
            line = part;
            n = pn
        } else {
            line.push_str(word);
            n += ww
        }
    }
    if !line.is_empty() {
        lines.push(line)
    }
    lines.join("\n    ")
}
