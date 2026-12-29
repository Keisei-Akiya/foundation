use super::{flow_html, tree};
use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Read;
use unicode_width::UnicodeWidthChar;

const MAX_INPUT: u64 = 1 << 20;
const TREE_COLUMNS: usize = 12;

#[derive(Clone, Copy)]
enum Kind {
    Tree,
    Flow,
}

pub(super) fn run() -> i32 {
    let mut raw = String::new();
    if std::io::stdin()
        .take(MAX_INPUT)
        .read_to_string(&mut raw)
        .is_err()
    {
        return 1;
    }
    let text = serde_json::from_str::<Value>(&raw)
        .ok()
        .and_then(|payload| payload.get("response_text")?.as_str().map(str::to_owned));
    let replaced = text.and_then(|text| transform(&text));
    println!(
        "{}",
        replaced.map_or_else(|| json!({}), |text| json!({ "text": text }))
    );
    0
}

fn transform(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut output: Vec<String> = Vec::with_capacity(lines.len());
    let mut replaced = false;
    let mut index = 0;
    while index < lines.len() {
        let block = opening(lines[index]).and_then(|kind| {
            let length = lines[index + 1..]
                .iter()
                .position(|line| line.trim_end() == "```")?;
            let body = &lines[index + 1..index + 1 + length];
            Some((preview(kind, body)?, length + 2))
        });
        match block {
            Some((directive, consumed)) => {
                output.push(directive);
                replaced = true;
                index += consumed;
            }
            None => {
                output.push(lines[index].to_owned());
                index += 1;
            }
        }
    }
    replaced.then(|| output.join("\n"))
}

fn opening(line: &str) -> Option<Kind> {
    match line.trim_end() {
        "```tree" => Some(Kind::Tree),
        "```flow" => Some(Kind::Flow),
        _ => None,
    }
}

fn preview(kind: Kind, body: &[&str]) -> Option<String> {
    let html = match kind {
        Kind::Tree => tree::html_from_nodes(outline(body)?).ok()?,
        Kind::Flow => flow_html::render(body)?,
    };
    let mut hasher = DefaultHasher::new();
    html.hash(&mut hasher);
    let path = tree::path(&format!("reply-{:016x}", hasher.finish()))
        .ok()?
        .with_extension("html");
    tree::atomic_write_bytes(&path, html.as_bytes()).ok()?;
    Some(format!("::preview{{file=\"{}\"}}", path.display()))
}

fn outline(body: &[&str]) -> Option<Vec<(String, Option<String>, String)>> {
    let lines: Vec<&&str> = body.iter().filter(|line| !line.trim().is_empty()).collect();
    let items = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let rest = line.trim_start_matches(' ');
            let indent = line.len() - rest.len();
            let bare_root = indent == 0
                && lines
                    .get(index + 1)
                    .is_some_and(|next| next.starts_with(' '));
            let label = rest
                .strip_prefix("- ")
                .or_else(|| bare_root.then_some(rest))?
                .trim();
            (indent % 2 == 0 && !label.is_empty()).then_some((indent / 2, label))
        })
        .collect::<Option<Vec<_>>>()?;
    let starts_at_root = items.first()?.0 == 0;
    let steps_down_by_one = items.windows(2).all(|pair| pair[1].0 <= pair[0].0 + 1);
    (starts_at_root && steps_down_by_one).then(|| {
        items
            .iter()
            .enumerate()
            .map(|(index, (depth, label))| {
                let parent = items[..index]
                    .iter()
                    .rposition(|item| item.0 + 1 == *depth)
                    .map(|position| format!("n{position}"));
                (format!("n{index}"), parent, wrap(label, TREE_COLUMNS))
            })
            .collect()
    })
}

pub(super) fn wrap(label: &str, columns: usize) -> String {
    label
        .chars()
        .fold((String::new(), 0), |(mut text, used), character| {
            let width = character.width().unwrap_or(0);
            if used + width > columns && used > 0 {
                text.push('\n');
                text.push(character);
                (text, width)
            } else {
                text.push(character);
                (text, used + width)
            }
        })
        .0
}
