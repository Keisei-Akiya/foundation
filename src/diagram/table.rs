use super::tree;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const MAX_TEXT: usize = 4096;
const MAX_ITEMS: usize = 1000;
const MAX_CELL_WIDTH: usize = 24;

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
    columns: Vec<Column>,
    rows: Vec<Row>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Column {
    id: String,
    label: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    label: String,
    cells: Vec<String>,
}

type ResultValue<T> = Result<T, (i32, String)>;

pub(super) fn run(args: &[String]) -> ResultValue<(String, i32)> {
    if args.len() < 2 || args[0] != "table" {
        return Err(usage());
    }
    match args[1].as_str() {
        "create" => {
            if args.len() != 9
                || args[3] != "--title"
                || args[5] != "--column-id"
                || args[7] != "--column-label"
            {
                return Err(usage());
            }
            let id = &args[2];
            tree::validate_id(id)?;
            let doc = Document {
                version: 1,
                r#type: "table".into(),
                title: args[4].clone(),
                body: Body {
                    columns: vec![Column {
                        id: args[6].clone(),
                        label: args[8].clone(),
                    }],
                    rows: Vec::new(),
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
        "column-add" | "column-set" => {
            if args.len() != 7 || args[3] != "--id" || args[5] != "--label" {
                return Err(usage());
            }
            let id = &args[2];
            tree::validate_id(id)?;
            let column = Column {
                id: args[4].clone(),
                label: args[6].clone(),
            };
            let mut doc = read(id)?;
            if args[1] == "column-add" {
                if doc
                    .body
                    .columns
                    .iter()
                    .any(|existing| existing.id == column.id)
                {
                    return Err((1, format!("duplicate column id: {}", column.id)));
                }
                doc.body.columns.push(column);
                for row in &mut doc.body.rows {
                    row.cells.push(String::new());
                }
            } else {
                let index = doc
                    .body
                    .columns
                    .iter()
                    .position(|existing| existing.id == column.id)
                    .ok_or((1, format!("unknown column id: {}", column.id)))?;
                doc.body.columns[index] = column;
            }
            validate(&doc)?;
            tree::atomic_write(&tree::path(id)?, &doc)?;
            Ok((String::new(), 0))
        }
        "column-remove" => {
            if args.len() != 4 {
                return Err(usage());
            }
            let id = &args[2];
            tree::validate_id(id)?;
            let mut doc = read(id)?;
            let index = doc
                .body
                .columns
                .iter()
                .position(|column| column.id == args[3])
                .ok_or((1, format!("unknown column id: {}", args[3])))?;
            doc.body.columns.remove(index);
            for row in &mut doc.body.rows {
                row.cells.remove(index);
            }
            validate(&doc)?;
            tree::atomic_write(&tree::path(id)?, &doc)?;
            Ok((String::new(), 0))
        }
        "row-add" | "row-set" => {
            if args.len() < 9
                || args[3] != "--id"
                || args[5] != "--label"
                || !(args.len() - 7).is_multiple_of(2)
            {
                return Err(usage());
            }
            let id = &args[2];
            tree::validate_id(id)?;
            let mut cells = Vec::new();
            for pair in args[7..].as_chunks::<2>().0 {
                if pair[0] != "--cell" {
                    return Err(usage());
                }
                cells.push(pair[1].clone());
            }
            let mut doc = read(id)?;
            let row = Row {
                id: args[4].clone(),
                label: args[6].clone(),
                cells,
            };
            if args[1] == "row-add" {
                if doc.body.rows.iter().any(|existing| existing.id == row.id) {
                    return Err((1, format!("duplicate row id: {}", row.id)));
                }
                doc.body.rows.push(row);
            } else {
                let index = doc
                    .body
                    .rows
                    .iter()
                    .position(|existing| existing.id == row.id)
                    .ok_or((1, format!("unknown row id: {}", row.id)))?;
                doc.body.rows[index] = row;
            }
            validate(&doc)?;
            tree::atomic_write(&tree::path(id)?, &doc)?;
            Ok((String::new(), 0))
        }
        "row-remove" => {
            if args.len() != 4 {
                return Err(usage());
            }
            let id = &args[2];
            tree::validate_id(id)?;
            let mut doc = read(id)?;
            let before = doc.body.rows.len();
            doc.body.rows.retain(|row| row.id != args[3]);
            if before == doc.body.rows.len() {
                return Err((1, format!("unknown row id: {}", args[3])));
            }
            validate(&doc)?;
            tree::atomic_write(&tree::path(id)?, &doc)?;
            Ok((String::new(), 0))
        }
        "render" => {
            if args.len() != 3 && args.len() != 5 {
                return Err(usage());
            }
            let id = &args[2];
            tree::validate_id(id)?;
            let width = if args.len() == 5 && args[3] == "--width" {
                args[4]
                    .parse::<usize>()
                    .ok()
                    .filter(|width| *width >= 8)
                    .ok_or(usage())?
            } else if args.len() == 3 {
                80
            } else {
                return Err(usage());
            };
            let doc = read(id)?;
            Ok((render(&doc, width), 0))
        }
        _ => Err(usage()),
    }
}

fn usage() -> (i32, String) {
    (2, "usage: foundation diagram table <create ID --title TITLE --column-id ID --column-label LABEL | column-add ID --id ID --label LABEL | column-set ID --id ID --label LABEL | column-remove ID COLUMN_ID | row-add ID --id ID --label LABEL --cell VALUE... | row-set ID --id ID --label LABEL --cell VALUE... | row-remove ID ROW_ID | render ID [--width N]>".into())
}

fn validate(doc: &Document) -> ResultValue<()> {
    if doc.version != 1 || doc.r#type != "table" {
        return Err((1, "unknown diagram type or version".into()));
    }
    if doc.title.trim().is_empty() || doc.title.len() > MAX_TEXT {
        return Err((1, "required title is missing or too long".into()));
    }
    if doc.body.columns.is_empty() || doc.body.columns.len() > MAX_ITEMS {
        return Err((
            1,
            format!("column limit exceeded or table is empty (max {MAX_ITEMS})"),
        ));
    }
    if doc.body.rows.len() > MAX_ITEMS {
        return Err((1, format!("row limit exceeded (max {MAX_ITEMS})")));
    }
    let mut column_ids = HashSet::new();
    for column in &doc.body.columns {
        validate_text("column id", &column.id)?;
        validate_text("column label", &column.label)?;
        if !column_ids.insert(column.id.as_str()) {
            return Err((1, format!("duplicate column id: {}", column.id)));
        }
    }
    let mut row_ids = HashSet::new();
    for row in &doc.body.rows {
        validate_text("row id", &row.id)?;
        validate_text("row label", &row.label)?;
        if !row_ids.insert(row.id.as_str()) {
            return Err((1, format!("duplicate row id: {}", row.id)));
        }
        if row.cells.len() != doc.body.columns.len() {
            return Err((1, "cell count does not match column count".into()));
        }
        for cell in &row.cells {
            if cell.len() > MAX_TEXT {
                return Err((1, "cell is too long".into()));
            }
            reject_ambiguous_glyphs("cell", cell)?;
        }
    }
    reject_ambiguous_glyphs("title", &doc.title)
}

fn validate_text(field: &str, value: &str) -> ResultValue<()> {
    if value.trim().is_empty() || value.len() > MAX_TEXT || value.chars().any(char::is_control) {
        return Err((1, format!("required {field} is missing or too long")));
    }
    reject_ambiguous_glyphs(field, value)
}

fn reject_ambiguous_glyphs(field: &str, value: &str) -> ResultValue<()> {
    if value.contains(['✔', '⚠']) {
        return Err((
            1,
            format!(
                "{field} contains width-ambiguous symbol ✔ or ⚠; use ✓, ✗, ?, or ASCII instead"
            ),
        ));
    }
    Ok(())
}

fn read(id: &str) -> ResultValue<Document> {
    let path = tree::path(id)?;
    let metadata =
        fs::symlink_metadata(&path).map_err(|error| (1, format!("read diagram: {error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err((1, "diagram file must be a regular file".into()));
    }
    let bytes = fs::read(path).map_err(|error| (1, format!("read diagram: {error}")))?;
    let doc: Document = serde_json::from_slice(&bytes)
        .map_err(|error| (1, format!("invalid diagram JSON: {error}")))?;
    validate(&doc)?;
    Ok(doc)
}

fn render(doc: &Document, width: usize) -> String {
    let headers: Vec<&str> = std::iter::once("選択肢")
        .chain(doc.body.columns.iter().map(|column| column.label.as_str()))
        .collect();
    let mut natural: Vec<usize> = headers
        .iter()
        .map(|text| UnicodeWidthStr::width(*text).clamp(1, MAX_CELL_WIDTH))
        .collect();
    for row in &doc.body.rows {
        natural[0] =
            natural[0].max(UnicodeWidthStr::width(row.label.as_str()).clamp(1, MAX_CELL_WIDTH));
        for (index, cell) in row.cells.iter().enumerate() {
            natural[index + 1] = natural[index + 1]
                .max(UnicodeWidthStr::width(cell.as_str()).clamp(1, MAX_CELL_WIDTH));
        }
    }
    let mut widths = vec![natural[0].min(width.saturating_sub(5).max(1))];
    let mut omitted = 0;
    for col_width in natural.iter().skip(1) {
        if widths.iter().sum::<usize>() + col_width + 3 * (widths.len() + 1) < width {
            widths.push(*col_width);
        } else {
            omitted += 1;
        }
    }
    if omitted > 0 {
        let marker_width =
            width.saturating_sub(widths.iter().sum::<usize>() + 3 * (widths.len() + 1) + 1);
        if marker_width > 0 {
            widths.push(marker_width);
        }
    }
    let included = widths.len() - usize::from(omitted > 0 && widths.len() > 1);
    let mut lines = vec![doc.title.clone()];
    lines.push(format_row(&headers, &widths, included));
    lines.push(format!(
        "+{}+",
        widths
            .iter()
            .map(|width| "-".repeat(width + 2))
            .collect::<Vec<_>>()
            .join("+")
    ));
    for row in &doc.body.rows {
        let mut values = vec![row.label.as_str()];
        values.extend(row.cells.iter().map(String::as_str));
        lines.push(format_row(&values, &widths, included));
    }
    if omitted > 0 {
        lines.push(format!("[列を{omitted}列省略]"));
    }
    lines.join("\n") + "\n"
}

fn format_row(values: &[&str], widths: &[usize], included: usize) -> String {
    let parts = widths
        .iter()
        .enumerate()
        .map(|(index, cell_width)| {
            let value = if index < included {
                values.get(index).copied().unwrap_or("")
            } else {
                "省略"
            };
            let fit_value = fit(value, *cell_width);
            let padding = cell_width.saturating_sub(UnicodeWidthStr::width(fit_value.as_str()));
            format!(" {fit_value}{} ", " ".repeat(padding))
        })
        .collect::<Vec<_>>();
    format!("|{}|", parts.join("|"))
}

fn fit(value: &str, width: usize) -> String {
    let mut output = String::new();
    let mut used = 0;
    for grapheme in UnicodeSegmentation::graphemes(value, true) {
        let next = UnicodeWidthStr::width(grapheme);
        if used + next > width {
            break;
        }
        output.push_str(grapheme);
        used += next;
    }
    output
}
