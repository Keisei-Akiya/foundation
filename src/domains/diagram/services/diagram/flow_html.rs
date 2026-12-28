use super::reply::wrap;
use std::collections::{HashMap, HashSet};

const MAX_EDGES: usize = 200;
const MAX_LABEL: usize = 200;
const LABEL_COLUMNS: usize = 18;
const BOX_WIDTH: usize = 150;
const GAP_X: usize = 24;
const GAP_Y: usize = 44;
const LINE_HEIGHT: usize = 18;
const PADDING: usize = 16;
const LANE: usize = 26;

struct Edge<'a> {
    from: &'a str,
    to: &'a str,
    label: &'a str,
}

struct Layout<'a> {
    depth: HashMap<&'a str, usize>,
    center: HashMap<&'a str, usize>,
    lines: HashMap<&'a str, Vec<String>>,
    tops: Vec<usize>,
    heights: Vec<usize>,
    body_width: usize,
}

impl Layout<'_> {
    fn box_height(&self, name: &str) -> usize {
        self.lines[name].len() * LINE_HEIGHT + PADDING
    }
}

pub(super) fn render(body: &[&str]) -> Option<String> {
    let edges = parse(body)?;
    let mut seen = HashSet::new();
    let names: Vec<&str> = edges
        .iter()
        .flat_map(|edge| [edge.from, edge.to])
        .filter(|name| seen.insert(*name))
        .collect();
    let layout = layout(&names, &edges);
    let skips = |edge: &&Edge| layout.depth[edge.to] != layout.depth[edge.from] + 1;
    let lanes: Vec<&Edge> = edges.iter().filter(skips).collect();
    let width = layout.body_width + LANE * (lanes.len() + 2);
    let height = layout.tops.last()? + layout.heights.last()? + GAP_Y / 2;
    let paths: String = edges
        .iter()
        .map(|edge| {
            let lane = lanes
                .iter()
                .position(|other| std::ptr::eq(*other, edge))
                .map(|index| LANE + layout.body_width + LANE * (index + 1));
            let only_incoming = edges.iter().filter(|other| other.to == edge.to).count() == 1;
            draw_edge(&layout, edge, lane, only_incoming)
        })
        .collect();
    let boxes: String = names.iter().map(|name| draw_node(&layout, name)).collect();
    Some(format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>\n\
rect{{fill:var(--card);stroke:var(--border);stroke-width:1.5}}text{{fill:var(--foreground);font-size:13px}}\
.l{{fill:none;stroke:var(--muted-foreground);stroke-width:1.5}}.e{{font-size:12px;fill:var(--muted-foreground)}}\
marker path{{fill:var(--muted-foreground)}}\n</style></head><body>\
<svg viewBox=\"0 0 {width} {height}\" style=\"display:block;width:100%;max-width:{width}px\">\
<defs><marker id=\"a\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto\">\
<path d=\"M0 0L8 4L0 8z\"/></marker></defs>{paths}{boxes}</svg></body></html>\n"
    ))
}

fn parse<'a>(body: &[&'a str]) -> Option<Vec<Edge<'a>>> {
    let edges = body
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (from, rest) = line.split_once("->")?;
            let (to, label) = rest.split_once(" : ").unwrap_or((rest, ""));
            let edge = Edge {
                from: from.trim(),
                to: to.trim(),
                label: label.trim(),
            };
            let fits = [edge.from, edge.to, edge.label]
                .iter()
                .all(|text| text.len() <= MAX_LABEL);
            (!edge.from.is_empty() && !edge.to.is_empty() && fits).then_some(edge)
        })
        .collect::<Option<Vec<_>>>()?;
    (!edges.is_empty() && edges.len() <= MAX_EDGES).then_some(edges)
}

fn visit<'a>(
    name: &'a str,
    edges: &[Edge<'a>],
    path: &mut HashSet<&'a str>,
    seen: &mut HashSet<&'a str>,
    order: &mut Vec<&'a str>,
    back: &mut HashSet<(&'a str, &'a str)>,
) {
    if !seen.insert(name) {
        return;
    }
    path.insert(name);
    for edge in edges.iter().filter(|edge| edge.from == name) {
        if path.contains(edge.to) {
            back.insert((edge.from, edge.to));
        } else {
            visit(edge.to, edges, path, seen, order, back);
        }
    }
    path.remove(name);
    order.push(name);
}

fn depths<'a>(names: &[&'a str], edges: &[Edge<'a>]) -> HashMap<&'a str, usize> {
    let (mut seen, mut order, mut back) = (HashSet::new(), Vec::new(), HashSet::new());
    for name in names {
        visit(
            name,
            edges,
            &mut HashSet::new(),
            &mut seen,
            &mut order,
            &mut back,
        );
    }
    order.iter().rev().fold(
        names.iter().map(|name| (*name, 0)).collect(),
        |mut depth, name| {
            let next = depth[name] + 1;
            for edge in edges
                .iter()
                .filter(|edge| edge.from == *name && !back.contains(&(edge.from, edge.to)))
            {
                let current = depth.entry(edge.to).or_insert(0);
                *current = (*current).max(next);
            }
            depth
        },
    )
}

fn layout<'a>(names: &[&'a str], edges: &[Edge<'a>]) -> Layout<'a> {
    let depth = depths(names, edges);
    let levels = depth.values().copied().max().unwrap_or(0) + 1;
    let rows: Vec<Vec<&str>> = (0..levels)
        .map(|level| {
            names
                .iter()
                .copied()
                .filter(|name| depth[name] == level)
                .collect()
        })
        .collect();
    let lines: HashMap<&str, Vec<String>> = names
        .iter()
        .map(|name| {
            let wrapped = wrap(name, LABEL_COLUMNS);
            (*name, wrapped.split('\n').map(str::to_owned).collect())
        })
        .collect();
    let heights: Vec<usize> = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|name| lines[name].len() * LINE_HEIGHT + PADDING)
                .max()
                .unwrap_or(0)
        })
        .collect();
    let tops = heights
        .iter()
        .scan(GAP_Y / 2, |top, height| {
            let current = *top;
            *top += height + GAP_Y;
            Some(current)
        })
        .collect();
    let row_width = |row: &Vec<&str>| (row.len() * (BOX_WIDTH + GAP_X)).saturating_sub(GAP_X);
    let body_width = rows.iter().map(row_width).max().unwrap_or(0);
    let center = rows
        .iter()
        .flat_map(|row| {
            let left = LANE + (body_width - row_width(row)) / 2;
            row.iter().enumerate().map(move |(index, name)| {
                (*name, left + index * (BOX_WIDTH + GAP_X) + BOX_WIDTH / 2)
            })
        })
        .collect();
    Layout {
        depth,
        center,
        lines,
        tops,
        heights,
        body_width,
    }
}

fn draw_edge(layout: &Layout, edge: &Edge, lane: Option<usize>, only_incoming: bool) -> String {
    let (x1, x2) = (layout.center[edge.from], layout.center[edge.to]);
    let source = layout.depth[edge.from];
    let y1 = layout.tops[source] + layout.box_height(edge.from);
    let y2 = layout.tops[layout.depth[edge.to]];
    let points = match lane {
        None => format!("M{x1} {y1}V{}H{x2}V{y2}", y2 - GAP_Y / 2),
        Some(lane) => format!(
            "M{x1} {y1}V{}H{lane}V{}H{x2}V{y2}",
            layout.tops[source] + layout.heights[source] + 10,
            y2 - 12
        ),
    };
    let (x, y) = if only_incoming {
        (x2 + 6, y2 - 7)
    } else {
        (x1 + 6, y1 + 14)
    };
    let label = if edge.label.is_empty() {
        String::new()
    } else {
        format!(
            "<text class=\"e\" x=\"{x}\" y=\"{y}\">{}</text>",
            escape(edge.label)
        )
    };
    format!("<path class=\"l\" marker-end=\"url(#a)\" d=\"{points}\"/>{label}")
}

fn draw_node(layout: &Layout, name: &str) -> String {
    let center = layout.center[name];
    let top = layout.tops[layout.depth[name]];
    let spans: String = layout.lines[name]
        .iter()
        .enumerate()
        .map(|(index, line)| {
            format!(
                "<tspan x=\"{center}\" y=\"{}\">{}</tspan>",
                top + 21 + index * LINE_HEIGHT,
                escape(line)
            )
        })
        .collect();
    format!(
        "<rect x=\"{}\" y=\"{top}\" width=\"{BOX_WIDTH}\" height=\"{}\" rx=\"8\"/><text text-anchor=\"middle\">{spans}</text>",
        center - BOX_WIDTH / 2,
        layout.box_height(name)
    )
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
