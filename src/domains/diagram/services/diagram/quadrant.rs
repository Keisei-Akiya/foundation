use super::tree;
use serde::{Deserialize, Serialize};
use std::fs;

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
    x_label: String,
    y_label: String,
    points: Vec<Point>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    id: String,
    label: String,
    x: i32,
    y: i32,
}
type ResultValue<T> = Result<T, (i32, String)>;

pub(super) fn run(args: &[String]) -> ResultValue<(String, i32)> {
    if args.len() < 2 || args[0] != "quadrant" {
        return Err(usage());
    }
    match args[1].as_str() {
        "create"
            if args.len() == 9
                && args[3] == "--title"
                && args[5] == "--x-label"
                && args[7] == "--y-label" =>
        {
            let id = &args[2];
            tree::validate_id(id)?;
            let doc = Document {
                version: 1,
                r#type: "quadrant".into(),
                title: args[4].clone(),
                body: Body {
                    x_label: args[6].clone(),
                    y_label: args[8].clone(),
                    points: vec![],
                },
            };
            validate(&doc)?;
            let path = tree::path(id)?;
            if path.exists() {
                return Err((1, "diagram already exists".into()));
            }
            tree::atomic_write(&path, &doc)?;
            Ok((path.display().to_string(), 0))
        }
        "add" | "set"
            if args.len() == 11
                && args[3] == "--id"
                && args[5] == "--label"
                && args[7] == "--x"
                && args[9] == "--y" =>
        {
            let id = &args[2];
            tree::validate_id(id)?;
            let point = Point {
                id: args[4].clone(),
                label: args[6].clone(),
                x: coord(&args[8])?,
                y: coord(&args[10])?,
            };
            let mut doc = read(id)?;
            if args[1] == "add" {
                if doc.body.points.iter().any(|p| p.id == point.id) {
                    return Err((1, format!("duplicate point id: {}", point.id)));
                }
                doc.body.points.push(point);
            } else {
                let i = doc
                    .body
                    .points
                    .iter()
                    .position(|p| p.id == point.id)
                    .ok_or((1, format!("unknown point id: {}", point.id)))?;
                doc.body.points[i] = point;
            }
            validate(&doc)?;
            tree::atomic_write(&tree::path(id)?, &doc)?;
            Ok((String::new(), 0))
        }
        "remove" if args.len() == 4 => {
            let id = &args[2];
            tree::validate_id(id)?;
            let mut doc = read(id)?;
            let n = doc.body.points.len();
            doc.body.points.retain(|p| p.id != args[3]);
            if n == doc.body.points.len() {
                return Err((1, format!("unknown point id: {}", args[3])));
            }
            validate(&doc)?;
            tree::atomic_write(&tree::path(id)?, &doc)?;
            Ok((String::new(), 0))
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
            Ok((render(&read(id)?, width), 0))
        }
        _ => Err(usage()),
    }
}
fn coord(value: &str) -> ResultValue<i32> {
    value
        .parse::<i32>()
        .ok()
        .filter(|n| (-100..=100).contains(n))
        .ok_or((1, "coordinate must be an integer from -100 to 100".into()))
}
fn validate_id(value: &str) -> ResultValue<()> {
    if value.is_empty()
        || value.len() > 80
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        Err((1, "invalid point id".into()))
    } else {
        Ok(())
    }
}
fn text(name: &str, value: &str) -> ResultValue<()> {
    if value.trim().is_empty() || value.len() > MAX_TEXT || value.chars().any(char::is_control) {
        Err((1, format!("invalid {name}")))
    } else {
        Ok(())
    }
}
fn validate(doc: &Document) -> ResultValue<()> {
    if doc.version != 1 || doc.r#type != "quadrant" {
        return Err((1, "unknown diagram type or version".into()));
    }
    text("title", &doc.title)?;
    text("x-axis label", &doc.body.x_label)?;
    text("y-axis label", &doc.body.y_label)?;
    if doc.body.points.len() > MAX_ITEMS {
        return Err((1, "point limit exceeded".into()));
    }
    let mut ids = std::collections::HashSet::new();
    for p in &doc.body.points {
        validate_id(&p.id)?;
        text("point label", &p.label)?;
        if !(-100..=100).contains(&p.x) || !(-100..=100).contains(&p.y) {
            return Err((1, "coordinate out of range".into()));
        }
        if !ids.insert(&p.id) {
            return Err((1, format!("duplicate point id: {}", p.id)));
        }
    }
    Ok(())
}
fn read(id: &str) -> ResultValue<Document> {
    let path = tree::path(id)?;
    let meta = fs::symlink_metadata(&path).map_err(|e| (1, format!("read diagram: {e}")))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err((1, "diagram file must be a regular file".into()));
    }
    let doc: Document =
        serde_json::from_slice(&fs::read(path).map_err(|e| (1, format!("read diagram: {e}")))?)
            .map_err(|e| (1, format!("invalid diagram JSON: {e}")))?;
    validate(&doc)?;
    Ok(doc)
}
fn render(doc: &Document, width: usize) -> String {
    let mut lines = vec![doc.title.clone(), format!("  {} ↑", doc.body.y_label)];
    let max_label = doc
        .body
        .points
        .iter()
        .map(|p| p.label.chars().count())
        .max()
        .unwrap_or(0)
        .min(width.saturating_sub(12));
    let mut grid = vec![vec![" ".to_owned(); 21]; 11];
    for p in &doc.body.points {
        let x = ((p.x + 100) / 10) as usize;
        let y = ((100 - p.y) / 20) as usize;
        grid[y][x] = p.label.chars().take(max_label.max(1)).collect();
    }
    for (i, row) in grid.iter().enumerate() {
        let cells = row
            .iter()
            .map(|s| if s.is_empty() { " " } else { s.as_str() })
            .collect::<Vec<_>>()
            .join(" ");
        lines.push(format!("{:>3} │ {}", 100_i32 - (i as i32) * 20, cells));
    }
    lines.push(format!(
        "   └{}→ {}",
        "─".repeat(41.min(width.saturating_sub(8))),
        doc.body.x_label
    ));
    if doc
        .body
        .points
        .iter()
        .any(|p| p.label.chars().count() > max_label)
    {
        lines.push("注: ラベルを省略した。".into());
    }
    lines.push("凡例:".into());
    lines.extend(
        doc.body
            .points
            .iter()
            .map(|p| format!("{} ({}, {})", p.label, p.x, p.y)),
    );
    lines.join("\n")
}
fn usage() -> (i32, String) {
    (2, "usage: foundation diagram quadrant <create ID --title TITLE --x-label LABEL --y-label LABEL | add ID --id ID --label LABEL --x N --y N | set ID --id ID --label LABEL --x N --y N | remove ID POINT_ID | render ID [--width N]>".into())
}
