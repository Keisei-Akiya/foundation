use super::tree;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
};

type R<T> = Result<T, (i32, String)>;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u32,
    r#type: String,
    title: String,
    body: Body,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    items: Vec<Item>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum Item {
    SingleChoice {
        id: String,
        label: String,
        options: Vec<OptionItem>,
    },
    MultipleChoice {
        id: String,
        label: String,
        options: Vec<OptionItem>,
    },
    YesNo {
        id: String,
        label: String,
    },
    FreeText {
        id: String,
        label: String,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OptionItem {
    id: String,
    label: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
enum Answer {
    SingleChoice(String),
    MultipleChoice(Vec<String>),
    YesNo(bool),
    FreeText(String),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Results {
    version: u32,
    answers: HashMap<String, Answer>,
}
impl Item {
    fn id(&self) -> &str {
        match self {
            Self::SingleChoice { id, .. }
            | Self::MultipleChoice { id, .. }
            | Self::YesNo { id, .. }
            | Self::FreeText { id, .. } => id,
        }
    }
    fn label(&self) -> &str {
        match self {
            Self::SingleChoice { label, .. }
            | Self::MultipleChoice { label, .. }
            | Self::YesNo { label, .. }
            | Self::FreeText { label, .. } => label,
        }
    }
}

pub(super) fn run(args: &[String]) -> R<(String, i32)> {
    if args.len() < 2 || args[0] != "form" {
        return Err(usage());
    }
    match args[1].as_str() {
        "create" if args.len() == 5 && args[3] == "--title" => {
            let id = &args[2];
            tree::validate_id(id)?;
            let d = Document {
                version: 1,
                r#type: "form".into(),
                title: args[4].clone(),
                body: Body { items: vec![] },
            };
            validate(&d)?;
            let p = tree::path(id)?;
            if p.exists() {
                return Err((1, "diagram already exists".into()));
            }
            tree::atomic_write(&p, &d)?;
            Ok((String::new(), 0))
        }
        "add"
            if args.len() >= 9
                && args[3] == "--item-id"
                && args[5] == "--kind"
                && args[7] == "--label" =>
        {
            let id = &args[2];
            tree::validate_id(id)?;
            let opts = parse_options(&args[9..])?;
            let item = match args[6].as_str() {
                "single-choice" => Item::SingleChoice {
                    id: args[4].clone(),
                    label: args[8].clone(),
                    options: opts,
                },
                "multiple-choice" => Item::MultipleChoice {
                    id: args[4].clone(),
                    label: args[8].clone(),
                    options: opts,
                },
                "yes-no" if opts.is_empty() => Item::YesNo {
                    id: args[4].clone(),
                    label: args[8].clone(),
                },
                "free-text" if opts.is_empty() => Item::FreeText {
                    id: args[4].clone(),
                    label: args[8].clone(),
                },
                _ => return Err(usage()),
            };
            let mut d = read(id)?;
            if d.body.items.iter().any(|x| x.id() == item.id()) {
                return Err((1, format!("duplicate item id: {}", item.id())));
            }
            d.body.items.push(item);
            validate(&d)?;
            tree::atomic_write(&tree::path(id)?, &d)?;
            Ok((String::new(), 0))
        }
        "answer" if args.len() >= 5 => {
            let id = &args[2];
            tree::validate_id(id)?;
            let d = read(id)?;
            let item = d
                .body
                .items
                .iter()
                .find(|i| i.id() == args[3])
                .ok_or((1, format!("unknown item id: {}", args[3])))?;
            if args[4] == "--clear" {
                if args.len() != 5 {
                    return Err(usage());
                }
                if !matches!(item, Item::MultipleChoice { .. }) {
                    return Err((1, "only multiple-choice answers can be cleared".into()));
                }
                if let Some(mut r) = read_results(id)? {
                    if r.answers.remove(&args[3]).is_some() {
                        validate_results(&d, &r)?;
                        tree::atomic_write(&result_path(id)?, &r)?;
                    }
                }
                return Ok((String::new(), 0));
            }
            let answer = parse_answer(item, &args[4..])?;
            let mut r = read_results(id)?.unwrap_or(Results {
                version: 1,
                answers: HashMap::new(),
            });
            r.answers.insert(args[3].clone(), answer);
            validate_results(&d, &r)?;
            tree::atomic_write(&result_path(id)?, &r)?;
            Ok((String::new(), 0))
        }
        "status" | "read" if args.len() == 3 => {
            let id = &args[2];
            tree::validate_id(id)?;
            read(id)?;
            match read_results(id) {
                Ok(None) => {
                    if args[1] == "status" {
                        Ok(("unanswered".into(), 3))
                    } else {
                        Err((3, "unanswered".into()))
                    }
                }
                Err((4, _)) => {
                    if args[1] == "status" {
                        Ok(("corrupt".into(), 4))
                    } else {
                        Err((4, "corrupt form results".into()))
                    }
                }
                Err(e) => Err(e),
                Ok(Some(r)) => {
                    if args[1] == "status" {
                        let empty = r.answers.is_empty();
                        Ok((
                            (if empty { "unanswered" } else { "answered" }).into(),
                            if empty { 3 } else { 0 },
                        ))
                    } else {
                        Ok((
                            serde_json::to_string(&r).map_err(|e| (1, e.to_string()))?,
                            0,
                        ))
                    }
                }
            }
        }
        "render" if args.len() == 3 => {
            let d = read(&args[2])?;
            let r = read_results(&args[2])?;
            Ok((render(&d, r.as_ref()), 0))
        }
        _ => Err(usage()),
    }
}
fn parse_options(args: &[String]) -> R<Vec<OptionItem>> {
    args.iter()
        .map(|a| {
            a.split_once('=')
                .map(|(id, label)| OptionItem {
                    id: id.into(),
                    label: label.into(),
                })
                .ok_or_else(usage)
        })
        .collect()
}
fn parse_answer(i: &Item, a: &[String]) -> R<Answer> {
    match i {
        Item::SingleChoice { options, .. }
            if a.len() == 1 && options.iter().any(|o| o.id == a[0]) =>
        {
            Ok(Answer::SingleChoice(a[0].clone()))
        }
        Item::MultipleChoice { options, .. }
            if !a.is_empty()
                && a.iter().all(|x| options.iter().any(|o| o.id == *x))
                && a.iter().collect::<HashSet<_>>().len() == a.len() =>
        {
            Ok(Answer::MultipleChoice(a.to_vec()))
        }
        Item::YesNo { .. } if a.len() == 1 && ["yes", "no"].contains(&a[0].as_str()) => {
            Ok(Answer::YesNo(a[0] == "yes"))
        }
        Item::FreeText { .. } if a.len() == 1 && valid_text(&a[0]) => {
            Ok(Answer::FreeText(a[0].clone()))
        }
        _ => Err((1, "invalid answer for form item".into())),
    }
}
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn valid_text(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 4096 && !s.chars().any(char::is_control)
}
pub(super) fn valid_document(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Document>(bytes)
        .ok()
        .is_some_and(|document| validate(&document).is_ok())
}

pub(super) fn management_answered(document: &[u8], result: &[u8]) -> Option<bool> {
    let document = serde_json::from_slice::<Document>(document).ok()?;
    validate(&document).ok()?;
    let result = serde_json::from_slice::<Results>(result).ok()?;
    validate_results(&document, &result).ok()?;
    Some(!result.answers.is_empty())
}

fn validate(d: &Document) -> R<()> {
    if d.version != 1 || d.r#type != "form" || !valid_text(&d.title) || d.body.items.len() > 1000 {
        return Err((1, "invalid form document".into()));
    }
    let mut ids = HashSet::new();
    for i in &d.body.items {
        if !valid_id(i.id()) || !valid_text(i.label()) || !ids.insert(i.id()) {
            return Err((1, "invalid or duplicate form item".into()));
        }
        if let Item::SingleChoice { options, .. } | Item::MultipleChoice { options, .. } = i {
            if options.is_empty() || options.len() > 9 {
                return Err((1, "invalid form options".into()));
            }
            let mut oi = HashSet::new();
            for o in options {
                if !valid_id(&o.id) || !valid_text(&o.label) || !oi.insert(&o.id) {
                    return Err((1, "invalid or duplicate option".into()));
                }
            }
        }
    }
    Ok(())
}
fn validate_results(d: &Document, r: &Results) -> R<()> {
    if r.version != 1 {
        return Err((4, "corrupt form results".into()));
    }
    for (id, a) in &r.answers {
        let Some(i) = d.body.items.iter().find(|i| i.id() == id) else {
            return Err((4, "corrupt form results: unknown item id".into()));
        };
        let ok = match (i, a) {
            (Item::SingleChoice { options, .. }, Answer::SingleChoice(v)) => {
                options.iter().any(|o| o.id == *v)
            }
            (Item::MultipleChoice { options, .. }, Answer::MultipleChoice(v)) => {
                !v.is_empty()
                    && v.iter().all(|x| options.iter().any(|o| o.id == *x))
                    && v.iter().collect::<HashSet<_>>().len() == v.len()
            }
            (Item::YesNo { .. }, Answer::YesNo(_)) => true,
            (Item::FreeText { .. }, Answer::FreeText(v)) => valid_text(v),
            _ => false,
        };
        if !ok {
            return Err((4, "corrupt form results: invalid answer".into()));
        }
    }
    Ok(())
}
fn read(id: &str) -> R<Document> {
    let p = tree::path(id)?;
    let m = fs::symlink_metadata(&p).map_err(|e| (1, e.to_string()))?;
    if m.file_type().is_symlink() || !m.is_file() {
        return Err((1, "form file must be a regular file".into()));
    }
    let d: Document = serde_json::from_slice(&fs::read(p).map_err(|e| (1, e.to_string()))?)
        .map_err(|e| (1, format!("invalid form JSON: {e}")))?;
    validate(&d)?;
    Ok(d)
}
fn result_path(id: &str) -> R<std::path::PathBuf> {
    Ok(tree::path(id)?.with_file_name(format!("{id}.result.json")))
}
fn read_results(id: &str) -> R<Option<Results>> {
    let p = result_path(id)?;
    let m = match fs::symlink_metadata(&p) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err((1, e.to_string())),
    };
    if m.file_type().is_symlink() || !m.is_file() {
        return Err((4, "corrupt form results".into()));
    }
    let r: Results =
        serde_json::from_slice(&fs::read(p).map_err(|_| (4, "corrupt form results".into()))?)
            .map_err(|_| (4, "corrupt form results".into()))?;
    validate_results(&read(id)?, &r)?;
    Ok(Some(r))
}
fn render(d: &Document, r: Option<&Results>) -> String {
    let mut o = d.title.clone();
    for i in &d.body.items {
        o.push_str(&format!("\n[{}] {}", i.id(), i.label()));
        match i {
            Item::SingleChoice { options, .. } | Item::MultipleChoice { options, .. } => {
                for x in options {
                    o.push_str(&format!("\n  - {}: {}", x.id, x.label))
                }
            }
            Item::YesNo { .. } => o.push_str("\n  yes / no"),
            Item::FreeText { .. } => o.push_str("\n  free text"),
        };
        if let Some(a) = r.and_then(|x| x.answers.get(i.id())) {
            o.push_str(&format!(
                "\n  answer: {}",
                serde_json::to_string(a).unwrap_or_default()
            ))
        }
    }
    o
}
fn usage() -> (i32, String) {
    (2,"usage: foundation diagram form create ID --title TITLE | form add ID --item-id ID --kind single-choice|multiple-choice|yes-no|free-text --label LABEL [OPTION_ID=LABEL ...] | form answer ID ITEM_ID VALUE...|--clear | form status|read|render ID".into())
}
