use super::tree;
use serde::{Deserialize, Serialize};
use std::fs;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const MAX_ITEMS: usize = 1000;
const MAX_TEXT: usize = 4096;
const CHART_CELLS: usize = 24;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    #[serde(deserialize_with = "deserialize_version")]
    version: u32,
    r#type: String,
    title: String,
    body: Body,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    kind: String,
    min: f64,
    max: f64,
    unit: String,
    points: Vec<Point>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    id: String,
    label: String,
    value: f64,
}
type ResultValue<T> = Result<T, (i32, String)>;

fn deserialize_version<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    if value.as_u64() == Some(1) || value.as_f64() == Some(1.0) {
        Ok(1)
    } else {
        Err(serde::de::Error::custom("version must be 1"))
    }
}

pub(super) fn run(args: &[String]) -> ResultValue<(String, i32)> {
    if args.len() < 2 || args[0] != "numeric" {
        return Err(usage());
    }
    match args[1].as_str() {
        "create"
            if args.len() == 13
                && args[3] == "--kind"
                && args[5] == "--title"
                && args[7] == "--min"
                && args[9] == "--max"
                && args[11] == "--unit" =>
        {
            let id = &args[2];
            tree::validate_id(id)?;
            let doc = Document {
                version: 1,
                r#type: "numeric".into(),
                title: args[6].clone(),
                body: Body {
                    kind: args[4].clone(),
                    min: number(&args[8])?,
                    max: number(&args[10])?,
                    unit: args[12].clone(),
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
        "add"
            if args.len() == 9
                && args[3] == "--point-id"
                && args[5] == "--label"
                && args[7] == "--value" =>
        {
            let id = &args[2];
            tree::validate_id(id)?;
            let point = Point {
                id: args[4].clone(),
                label: args[6].clone(),
                value: number(&args[8])?,
            };
            let mut doc = read(id)?;
            if doc.body.kind == "gauge" && !doc.body.points.is_empty() {
                return Err((1, "gauge accepts exactly one value".into()));
            }
            if doc.body.points.iter().any(|p| p.id == point.id) {
                return Err((1, format!("duplicate point id: {}", point.id)));
            }
            doc.body.points.push(point);
            validate(&doc)?;
            tree::atomic_write(&tree::path(id)?, &doc)?;
            Ok((String::new(), 0))
        }
        "set" if args.len() >= 5 && args[3] == "--point-id" => {
            let id = &args[2];
            tree::validate_id(id)?;
            let mut doc = read(id)?;
            let i = doc
                .body
                .points
                .iter()
                .position(|p| p.id == args[4])
                .ok_or((1, format!("unknown point id: {}", args[4])))?;
            let mut j = 5;
            while j < args.len() {
                match args[j].as_str() {
                    "--label" if j + 1 < args.len() => {
                        doc.body.points[i].label = args[j + 1].clone();
                        j += 2;
                    }
                    "--value" if j + 1 < args.len() => {
                        doc.body.points[i].value = number(&args[j + 1])?;
                        j += 2;
                    }
                    _ => return Err(usage()),
                }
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
            let width = if args.len() == 5 {
                args[4]
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n >= 16)
                    .ok_or_else(usage)?
            } else {
                80
            };
            Ok((render(&read(&args[2])?, width), 0))
        }
        _ => Err(usage()),
    }
}
fn number(value: &str) -> ResultValue<f64> {
    value
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or((1, "value must be a finite number".into()))
}
fn valid_id(value: &str) -> ResultValue<()> {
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
    if doc.version != 1
        || doc.r#type != "numeric"
        || !matches!(doc.body.kind.as_str(), "bar" | "trend" | "gauge")
    {
        return Err((1, "unknown numeric diagram kind or version".into()));
    }
    text("title", &doc.title)?;
    text("unit", &doc.body.unit)?;
    if !doc.body.min.is_finite() || !doc.body.max.is_finite() || doc.body.min >= doc.body.max {
        return Err((1, "numeric range must be finite and min < max".into()));
    }
    if doc.body.points.len() > MAX_ITEMS {
        return Err((1, "point limit exceeded".into()));
    }
    if doc.body.kind == "gauge" && doc.body.points.len() > 1 {
        return Err((1, "gauge accepts exactly one value".into()));
    }
    let mut ids = std::collections::HashSet::new();
    for p in &doc.body.points {
        valid_id(&p.id)?;
        text("point label", &p.label)?;
        if !p.value.is_finite() || p.value < doc.body.min || p.value > doc.body.max {
            return Err((
                1,
                format!(
                    "value for {} must be within [{}, {}]",
                    p.id, doc.body.min, doc.body.max
                ),
            ));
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
    let body = &doc.body;
    let value_width = body
        .points
        .iter()
        .map(|p| format_value(p.value, &body.unit).width())
        .max()
        .unwrap_or(0);
    let label_width = body
        .points
        .iter()
        .map(|p| p.label.width())
        .max()
        .unwrap_or(0);
    let cells = CHART_CELLS
        .min(width.saturating_sub(value_width + label_width + 4))
        .max(1);
    let mut lines = vec![
        format!("{} ({})", doc.title, body.kind),
        format!(
            "範囲: {}{} ～ {}{}",
            format_value(body.min, ""),
            body.unit,
            format_value(body.max, ""),
            body.unit
        ),
    ];
    if body.kind == "gauge" {
        if let Some(p) = body.points.first() {
            let filled = fraction(p.value, body.min, body.max, cells);
            lines.push(format!(
                "{} {}{} {}",
                p.label,
                "█".repeat(filled),
                "░".repeat(cells - filled),
                format_value(p.value, &body.unit)
            ));
        }
    } else if body.kind == "bar" {
        let baseline = fraction(0.0, body.min, body.max, cells);
        for p in &body.points {
            let at = fraction(p.value, body.min, body.max, cells);
            let bar = if p.value >= 0.0 {
                format!(
                    "{}{}",
                    " ".repeat(baseline.saturating_sub(at.min(baseline))),
                    "█".repeat(at.saturating_sub(baseline))
                )
            } else {
                format!(
                    "{}{}",
                    " ".repeat(at),
                    "█".repeat(baseline.saturating_sub(at))
                )
            };
            lines.push(format!(
                "{} {} {}",
                p.label,
                bar,
                format_value(p.value, &body.unit)
            ));
        }
    } else {
        let glyphs = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
        let trend = body
            .points
            .iter()
            .map(|p| glyphs[fraction(p.value, body.min, body.max, 7).min(7)])
            .collect::<String>();
        lines.push(format!("{} {}", trend, body.unit));
        lines.extend(
            body.points
                .iter()
                .map(|p| format!("{}: {}{}", p.label, format_value(p.value, ""), body.unit)),
        );
    }
    lines
        .into_iter()
        .map(|line| clip_line(&line, width))
        .collect::<Vec<_>>()
        .join("\n")
}
fn clip_line(value: &str, max: usize) -> String {
    let mut result = String::new();
    let mut used = 0;
    for grapheme in value.graphemes(true) {
        let cells = grapheme.width();
        if used + cells > max {
            if max > 0 && used < max {
                result.push('…');
            }
            break;
        }
        result.push_str(grapheme);
        used += cells;
    }
    result
}
fn fraction(value: f64, min: f64, max: f64, cells: usize) -> usize {
    let span = max * 0.5 - min * 0.5;
    let normalized = if span == 0.0 {
        (value - min) / (max - min)
    } else {
        (value * 0.5 - min * 0.5) / span
    };
    (normalized.clamp(0.0, 1.0) * cells as f64).round() as usize
}
fn format_value(value: f64, unit: &str) -> String {
    format!(
        "{}{}",
        if value == 0.0 {
            "0".into()
        } else {
            value.to_string()
        },
        unit
    )
}
fn usage() -> (i32, String) {
    (2, "usage: foundation diagram numeric <create ID --kind bar|trend|gauge --title TITLE --min N --max N --unit UNIT | add ID --point-id ID --label LABEL --value N | set ID --point-id ID [--label LABEL] [--value N] | remove ID POINT_ID | render ID [--width N]>".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(kind: &str, values: &[f64]) -> Document {
        Document {
            version: 1,
            r#type: "numeric".into(),
            title: "値".into(),
            body: Body {
                kind: kind.into(),
                min: -10.0,
                max: 10.0,
                unit: "件".into(),
                points: values
                    .iter()
                    .enumerate()
                    .map(|(i, v)| Point {
                        id: format!("p{i}"),
                        label: format!("項目{i}"),
                        value: *v,
                    })
                    .collect(),
            },
        }
    }
    #[test]
    fn rejects_nonfinite_and_out_of_range() {
        assert!(number("NaN").is_err());
        assert!(number("inf").is_err());
        assert!(validate(&doc("bar", &[11.0])).is_err());
    }
    #[test]
    fn renders_negative_zero_and_unicode_labels() {
        let mut d = doc("bar", &[-10.0, 0.0, 10.0]);
        d.body.points[0].label = "日".repeat(100);
        let text = render(&d, 18);
        assert!(text.contains("-10") && text.contains("0件") && text.contains("10件"));
        assert!(text.lines().all(|line| line.width() <= 18));
    }
    #[test]
    fn trend_order_is_input_order_and_gauge_is_single_value() {
        let mut d = doc("trend", &[8.0, -3.0, 0.0]);
        assert!(render(&d, 24).contains("▇▃▅"));
        d.body.kind = "gauge".into();
        assert!(validate(&d).is_err());
    }
    #[test]
    fn scales_ranges_near_f64_limits_without_overflow() {
        assert_eq!(fraction(0.0, -1.0e308, 1.0e308, 24), 12);
        let mut d = doc("trend", &[-1.0e308, 0.0, 1.0e308]);
        d.body.min = -1.0e308;
        d.body.max = 1.0e308;
        assert!(render(&d, 80).contains("▁▅█"));
    }
    #[test]
    fn numeric_text_limit_is_utf8_bytes() {
        assert!(text("title", &"日".repeat(1365)).is_ok());
        assert!(text("title", &"日".repeat(1366)).is_err());
    }
    #[test]
    fn rejects_empty_units_and_unknown_fields() {
        let mut d = doc("bar", &[0.0]);
        d.body.unit.clear();
        assert!(validate(&d).is_err());
        let json = r#"{"version":1,"type":"numeric","title":"x","extra":1,"body":{"kind":"bar","min":0,"max":1,"unit":"u","points":[]}}"#;
        assert!(serde_json::from_str::<Document>(json).is_err());
        let integral_float_version = r#"{"version":1.0,"type":"numeric","title":"x","body":{"kind":"bar","min":0,"max":1,"unit":"u","points":[]}}"#;
        assert!(serde_json::from_str::<Document>(integral_float_version).is_ok());
        let float_version = r#"{"version":1.5,"type":"numeric","title":"x","body":{"kind":"bar","min":0,"max":1,"unit":"u","points":[]}}"#;
        assert!(serde_json::from_str::<Document>(float_version).is_err());
    }
}
