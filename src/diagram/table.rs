use super::tree;
use serde::{Deserialize, Serialize};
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

enum Command {
    Create {
        id: String,
        doc: Document,
    },
    ColumnAdd {
        diagram_id: String,
        column: Column,
    },
    ColumnSet {
        diagram_id: String,
        column: Column,
    },
    ColumnRemove {
        diagram_id: String,
        column_id: String,
    },
    RowAdd {
        diagram_id: String,
        row: Row,
    },
    RowSet {
        diagram_id: String,
        row: Row,
    },
    RowRemove {
        diagram_id: String,
        row_id: String,
    },
    Render {
        diagram_id: String,
        width: usize,
    },
}

pub(super) fn run(args: &[String]) -> ResultValue<(String, i32)> {
    let command = parse(args)?;
    match command {
        Command::Create { id, doc } => create(&id, doc),
        command @ (Command::ColumnAdd { .. }
        | Command::ColumnSet { .. }
        | Command::ColumnRemove { .. }
        | Command::RowAdd { .. }
        | Command::RowSet { .. }
        | Command::RowRemove { .. }) => update_document(command),
        Command::Render { diagram_id, width } => render_document(&diagram_id, width),
    }
}

fn parse(args: &[String]) -> ResultValue<Command> {
    if args.len() < 2 || args[0] != "table" {
        return Err(usage());
    }
    match args[1].as_str() {
        "create" => parse_create(args),
        "column-add" => parse_column(args, true),
        "column-set" => parse_column(args, false),
        "column-remove" => parse_column_remove(args),
        "row-add" => parse_row(args, true),
        "row-set" => parse_row(args, false),
        "row-remove" => parse_row_remove(args),
        "render" => parse_render(args),
        _ => Err(usage()),
    }
}

fn parse_create(args: &[String]) -> ResultValue<Command> {
    if args.len() != 9
        || args[3] != "--title"
        || args[5] != "--column-id"
        || args[7] != "--column-label"
    {
        return Err(usage());
    }
    Ok(Command::Create {
        id: args[2].clone(),
        doc: Document {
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
        },
    })
}

fn parse_column(args: &[String], add: bool) -> ResultValue<Command> {
    if args.len() != 7 || args[3] != "--id" || args[5] != "--label" {
        return Err(usage());
    }
    let diagram_id = args[2].clone();
    let column = Column {
        id: args[4].clone(),
        label: args[6].clone(),
    };
    Ok(if add {
        Command::ColumnAdd { diagram_id, column }
    } else {
        Command::ColumnSet { diagram_id, column }
    })
}

fn parse_column_remove(args: &[String]) -> ResultValue<Command> {
    if args.len() != 4 {
        return Err(usage());
    }
    Ok(Command::ColumnRemove {
        diagram_id: args[2].clone(),
        column_id: args[3].clone(),
    })
}

fn parse_row(args: &[String], add: bool) -> ResultValue<Command> {
    if args.len() < 9
        || args[3] != "--id"
        || args[5] != "--label"
        || !(args.len() - 7).is_multiple_of(2)
    {
        return Err(usage());
    }
    let cells = args[7..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0] == "--cell").then(|| pair[1].clone()))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(usage)?;
    let diagram_id = args[2].clone();
    let row = Row {
        id: args[4].clone(),
        label: args[6].clone(),
        cells,
    };
    Ok(if add {
        Command::RowAdd { diagram_id, row }
    } else {
        Command::RowSet { diagram_id, row }
    })
}

fn parse_row_remove(args: &[String]) -> ResultValue<Command> {
    if args.len() != 4 {
        return Err(usage());
    }
    Ok(Command::RowRemove {
        diagram_id: args[2].clone(),
        row_id: args[3].clone(),
    })
}

fn parse_render(args: &[String]) -> ResultValue<Command> {
    if args.len() != 3 && args.len() != 5 {
        return Err(usage());
    }
    let width = if args.len() == 5 && args[3] == "--width" {
        args[4]
            .parse::<usize>()
            .ok()
            .filter(|width| *width >= 8)
            .ok_or_else(usage)?
    } else if args.len() == 3 {
        80
    } else {
        return Err(usage());
    };
    Ok(Command::Render {
        diagram_id: args[2].clone(),
        width,
    })
}

fn usage() -> (i32, String) {
    (2, "usage: foundation diagram table <create ID --title TITLE --column-id ID --column-label LABEL | column-add ID --id ID --label LABEL | column-set ID --id ID --label LABEL | column-remove ID COLUMN_ID | row-add ID --id ID --label LABEL --cell VALUE... | row-set ID --id ID --label LABEL --cell VALUE... | row-remove ID ROW_ID | render ID [--width N]>".into())
}

fn create(id: &str, doc: Document) -> ResultValue<(String, i32)> {
    tree::validate_id(id)?;
    validate(&doc)?;
    let path = tree::path(id)?;
    if path.exists() {
        return Err((1, "diagram already exists".into()));
    }
    tree::atomic_write(&path, &doc)?;
    Ok((path.display().to_string(), 0))
}

fn update_document(command: Command) -> ResultValue<(String, i32)> {
    let diagram_id = command_diagram_id(&command);
    tree::validate_id(diagram_id)?;
    let doc = read(diagram_id)?;
    let updated = apply(doc, &command)?;
    validate(&updated)?;
    tree::atomic_write(&tree::path(diagram_id)?, &updated)?;
    Ok((String::new(), 0))
}

fn command_diagram_id(command: &Command) -> &str {
    match command {
        Command::ColumnAdd { diagram_id, .. }
        | Command::ColumnSet { diagram_id, .. }
        | Command::ColumnRemove { diagram_id, .. }
        | Command::RowAdd { diagram_id, .. }
        | Command::RowSet { diagram_id, .. }
        | Command::RowRemove { diagram_id, .. } => diagram_id,
        Command::Create { .. } | Command::Render { .. } => "",
    }
}

fn render_document(diagram_id: &str, width: usize) -> ResultValue<(String, i32)> {
    tree::validate_id(diagram_id)?;
    read(diagram_id).map(|doc| (render(&doc, width), 0))
}

fn apply(doc: Document, command: &Command) -> ResultValue<Document> {
    match command {
        Command::Create { .. } | Command::Render { .. } => Ok(doc),
        Command::ColumnAdd { column, .. } => add_column(doc, column),
        Command::ColumnSet { column, .. } => set_column(doc, column),
        Command::ColumnRemove { column_id, .. } => remove_column(doc, column_id),
        Command::RowAdd { row, .. } => add_row(doc, row),
        Command::RowSet { row, .. } => set_row(doc, row),
        Command::RowRemove { row_id, .. } => remove_row(doc, row_id),
    }
}

fn add_column(mut doc: Document, column: &Column) -> ResultValue<Document> {
    if doc
        .body
        .columns
        .iter()
        .any(|existing| existing.id == column.id)
    {
        return Err((1, format!("duplicate column id: {}", column.id)));
    }
    doc.body.columns.push(column.clone());
    doc.body.rows = doc
        .body
        .rows
        .into_iter()
        .map(|mut row| {
            row.cells.push(String::new());
            row
        })
        .collect();
    Ok(doc)
}

fn set_column(mut doc: Document, column: &Column) -> ResultValue<Document> {
    let index = doc
        .body
        .columns
        .iter()
        .position(|existing| existing.id == column.id)
        .ok_or_else(|| (1, format!("unknown column id: {}", column.id)))?;
    doc.body.columns[index] = column.clone();
    Ok(doc)
}

fn remove_column(mut doc: Document, column_id: &str) -> ResultValue<Document> {
    let index = doc
        .body
        .columns
        .iter()
        .position(|column| column.id == column_id)
        .ok_or_else(|| (1, format!("unknown column id: {column_id}")))?;
    doc.body.columns.remove(index);
    doc.body.rows = doc
        .body
        .rows
        .into_iter()
        .map(|mut row| {
            row.cells.remove(index);
            row
        })
        .collect();
    Ok(doc)
}

fn add_row(mut doc: Document, row: &Row) -> ResultValue<Document> {
    if doc.body.rows.iter().any(|existing| existing.id == row.id) {
        return Err((1, format!("duplicate row id: {}", row.id)));
    }
    doc.body.rows.push(row.clone());
    Ok(doc)
}

fn set_row(mut doc: Document, row: &Row) -> ResultValue<Document> {
    let index = doc
        .body
        .rows
        .iter()
        .position(|existing| existing.id == row.id)
        .ok_or_else(|| (1, format!("unknown row id: {}", row.id)))?;
    doc.body.rows[index] = row.clone();
    Ok(doc)
}

fn remove_row(mut doc: Document, row_id: &str) -> ResultValue<Document> {
    let Some(index) = doc.body.rows.iter().position(|row| row.id == row_id) else {
        return Err((1, format!("unknown row id: {row_id}")));
    };
    doc.body.rows = doc
        .body
        .rows
        .into_iter()
        .enumerate()
        .filter_map(|(row_index, row)| (row_index != index).then_some(row))
        .collect();
    Ok(doc)
}

fn validate(doc: &Document) -> ResultValue<()> {
    validate_document_header(doc)
        .and_then(|()| validate_columns(&doc.body.columns))
        .and_then(|()| validate_rows(&doc.body.rows, doc.body.columns.len()))
        .and_then(|()| reject_ambiguous_glyphs("title", &doc.title))
}

fn validate_document_header(doc: &Document) -> ResultValue<()> {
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
    Ok(())
}

fn validate_columns(columns: &[Column]) -> ResultValue<()> {
    columns.iter().enumerate().try_for_each(|(index, column)| {
        validate_text("column id", &column.id)?;
        validate_text("column label", &column.label)?;
        reject_duplicate_id(
            "column",
            &column.id,
            columns
                .iter()
                .take(index)
                .map(|previous| previous.id.as_str()),
        )
    })
}

fn validate_rows(rows: &[Row], column_count: usize) -> ResultValue<()> {
    rows.iter().enumerate().try_for_each(|(index, row)| {
        validate_text("row id", &row.id)?;
        validate_text("row label", &row.label)?;
        reject_duplicate_id(
            "row",
            &row.id,
            rows.iter().take(index).map(|previous| previous.id.as_str()),
        )?;
        if row.cells.len() != column_count {
            return Err((1, "cell count does not match column count".into()));
        }
        row.cells.iter().try_for_each(|cell| validate_cell(cell))
    })
}

fn reject_duplicate_id<'a>(
    kind: &str,
    id: &str,
    previous_ids: impl Iterator<Item = &'a str>,
) -> ResultValue<()> {
    if previous_ids.into_iter().any(|previous| previous == id) {
        return Err((1, format!("duplicate {kind} id: {id}")));
    }
    Ok(())
}

fn validate_cell(cell: &str) -> ResultValue<()> {
    if cell.len() > MAX_TEXT {
        return Err((1, "cell is too long".into()));
    }
    reject_ambiguous_glyphs("cell", cell)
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
    let natural = headers
        .iter()
        .map(|text| UnicodeWidthStr::width(*text).clamp(1, MAX_CELL_WIDTH))
        .zip(
            std::iter::once(doc.body.rows.iter().map(|row| row.label.as_str()).collect()).chain(
                (0..doc.body.columns.len()).map(|index| {
                    doc.body
                        .rows
                        .iter()
                        .map(|row| row.cells[index].as_str())
                        .collect()
                }),
            ),
        )
        .map(|(header_width, value_widths): (usize, Vec<&str>)| {
            value_widths.iter().fold(header_width, |max_width, value| {
                max_width.max(UnicodeWidthStr::width(*value).clamp(1, MAX_CELL_WIDTH))
            })
        })
        .collect::<Vec<_>>();
    let (mut widths, omitted) = natural.iter().skip(1).fold(
        (vec![natural[0].min(width.saturating_sub(5).max(1))], 0usize),
        |(mut widths, omitted), col_width| {
            if widths.iter().sum::<usize>() + col_width + 3 * (widths.len() + 1) < width {
                widths.push(*col_width);
                (widths, omitted)
            } else {
                (widths, omitted + 1)
            }
        },
    );
    if omitted > 0 {
        let marker_width =
            width.saturating_sub(widths.iter().sum::<usize>() + 3 * (widths.len() + 1) + 1);
        if marker_width > 0 {
            widths = widths
                .into_iter()
                .chain(std::iter::once(marker_width))
                .collect();
        }
    }
    let included = widths.len() - usize::from(omitted > 0 && widths.len() > 1);
    let separator = format!(
        "+{}+",
        widths
            .iter()
            .map(|cell_width| "-".repeat(cell_width + 2))
            .collect::<Vec<_>>()
            .join("+")
    );
    let rows = doc.body.rows.iter().map(|row| {
        let values = std::iter::once(row.label.as_str())
            .chain(row.cells.iter().map(String::as_str))
            .collect::<Vec<_>>();
        format_row(&values, &widths, included)
    });
    let title = if UnicodeWidthStr::width(doc.title.as_str()) > width {
        format!("{}…", fit(&doc.title, width.saturating_sub(1)))
    } else {
        doc.title.clone()
    };
    std::iter::once(title)
        .chain(std::iter::once(format_row(&headers, &widths, included)))
        .chain(std::iter::once(separator))
        .chain(rows)
        .chain((omitted > 0).then(|| format!("[列を{omitted}列省略]")))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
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
    UnicodeSegmentation::graphemes(value, true)
        .scan(0usize, |used, grapheme| {
            let next = UnicodeWidthStr::width(grapheme);
            (*used + next <= width).then(|| {
                *used += next;
                grapheme
            })
        })
        .collect()
}
