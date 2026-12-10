use super::tree;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
};
use unicode_segmentation::UnicodeSegmentation;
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
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    id: String,
    label: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Edge {
    from: String,
    to: String,
    label: Option<String>,
}

enum Command {
    Create {
        id: String,
        document: Document,
    },
    NodeAdd {
        id: String,
        node: Node,
    },
    NodeSet {
        id: String,
        node: Node,
    },
    NodeRemove {
        id: String,
        node_id: String,
    },
    EdgeAdd {
        id: String,
        edge: Edge,
    },
    EdgeRemove {
        id: String,
        from: String,
        to: String,
    },
    Render {
        id: String,
        width: usize,
    },
}

pub(super) fn run(args: &[String]) -> ResultValue<(String, i32)> {
    match parse(args)? {
        Command::Create { id, document } => create(&id, document),
        command @ (Command::NodeAdd { .. }
        | Command::NodeSet { .. }
        | Command::NodeRemove { .. }
        | Command::EdgeAdd { .. }
        | Command::EdgeRemove { .. }) => update(command),
        Command::Render { id, width } => render_document(&id, width),
    }
}

fn parse(args: &[String]) -> ResultValue<Command> {
    if args.len() < 2 || args[0] != "flow" {
        return Err(usage());
    }
    match args[1].as_str() {
        "create"
            if args.len() == 9
                && args[3] == "--title"
                && args[5] == "--node-id"
                && args[7] == "--node-label" =>
        {
            Ok(Command::Create {
                id: args[2].clone(),
                document: Document {
                    version: 1,
                    r#type: "flow".into(),
                    title: args[4].clone(),
                    body: Body {
                        nodes: vec![Node {
                            id: args[6].clone(),
                            label: args[8].clone(),
                        }],
                        edges: Vec::new(),
                    },
                },
            })
        }
        "node-add" | "node-set" if args.len() == 7 && args[3] == "--id" && args[5] == "--label" => {
            let id = args[2].clone();
            let node = Node {
                id: args[4].clone(),
                label: args[6].clone(),
            };
            Ok(if args[1] == "node-add" {
                Command::NodeAdd { id, node }
            } else {
                Command::NodeSet { id, node }
            })
        }
        "node-remove" if args.len() == 4 => Ok(Command::NodeRemove {
            id: args[2].clone(),
            node_id: args[3].clone(),
        }),
        "edge-add"
            if args.len() == 8
                && args[3] == "--from"
                && args[5] == "--to"
                && args[7].starts_with("--label=") =>
        {
            Ok(Command::EdgeAdd {
                id: args[2].clone(),
                edge: Edge {
                    from: args[4].clone(),
                    to: args[6].clone(),
                    label: (!args[7][8..].is_empty()).then(|| args[7][8..].to_owned()),
                },
            })
        }
        "edge-add" if args.len() == 7 && args[3] == "--from" && args[5] == "--to" => {
            Ok(Command::EdgeAdd {
                id: args[2].clone(),
                edge: Edge {
                    from: args[4].clone(),
                    to: args[6].clone(),
                    label: None,
                },
            })
        }
        "edge-remove" if args.len() == 7 && args[3] == "--from" && args[5] == "--to" => {
            Ok(Command::EdgeRemove {
                id: args[2].clone(),
                from: args[4].clone(),
                to: args[6].clone(),
            })
        }
        "render" if args.len() == 3 => Ok(Command::Render {
            id: args[2].clone(),
            width: 80,
        }),
        "render" if args.len() == 5 && args[3] == "--width" => Ok(Command::Render {
            id: args[2].clone(),
            width: args[4]
                .parse::<usize>()
                .ok()
                .filter(|width| *width >= 8)
                .ok_or_else(usage)?,
        }),
        _ => Err(usage()),
    }
}

fn usage() -> (i32, String) {
    (2, "usage: foundation diagram flow <create ID --title TITLE --node-id ID --node-label LABEL | node-add ID --id ID --label LABEL | node-set ID --id ID --label LABEL | node-remove ID NODE_ID | edge-add ID --from ID --to ID [--label=LABEL] | edge-remove ID --from ID --to ID | render ID [--width N]>".into())
}

fn create(id: &str, document: Document) -> ResultValue<(String, i32)> {
    tree::validate_id(id)?;
    validate(&document)?;
    let path = tree::path(id)?;
    if path.exists() {
        return Err((1, "diagram already exists".into()));
    }
    tree::atomic_write(&path, &document)?;
    Ok((path.display().to_string(), 0))
}

fn update(command: Command) -> ResultValue<(String, i32)> {
    let id = match &command {
        Command::NodeAdd { id, .. }
        | Command::NodeSet { id, .. }
        | Command::NodeRemove { id, .. }
        | Command::EdgeAdd { id, .. }
        | Command::EdgeRemove { id, .. } => id.clone(),
        _ => unreachable!(),
    };
    tree::validate_id(&id)?;
    let mut document = read(&id)?;
    match command {
        Command::NodeAdd { node, .. } => {
            if document.body.nodes.iter().any(|old| old.id == node.id) {
                return Err((1, format!("duplicate node id: {}", node.id)));
            }
            document.body.nodes.push(node);
        }
        Command::NodeSet { node, .. } => {
            let index = document
                .body
                .nodes
                .iter()
                .position(|old| old.id == node.id)
                .ok_or_else(|| (1, format!("unknown node id: {}", node.id)))?;
            document.body.nodes[index] = node;
        }
        Command::NodeRemove { node_id, .. } => {
            if document
                .body
                .edges
                .iter()
                .any(|edge| edge.from == node_id || edge.to == node_id)
            {
                return Err((1, "cannot remove a node connected by an edge".into()));
            }
            let previous = document.body.nodes.len();
            document.body.nodes.retain(|node| node.id != node_id);
            if document.body.nodes.len() == previous {
                return Err((1, format!("unknown node id: {node_id}")));
            }
        }
        Command::EdgeAdd { edge, .. } => {
            if document
                .body
                .edges
                .iter()
                .any(|old| old.from == edge.from && old.to == edge.to)
            {
                return Err((1, "duplicate edge".into()));
            }
            document.body.edges.push(edge);
        }
        Command::EdgeRemove { from, to, .. } => {
            let previous = document.body.edges.len();
            document
                .body
                .edges
                .retain(|edge| edge.from != from || edge.to != to);
            if document.body.edges.len() == previous {
                return Err((1, format!("unknown edge: {from} -> {to}")));
            }
        }
        Command::Create { .. } | Command::Render { .. } => unreachable!(),
    }
    validate(&document)?;
    tree::atomic_write(&tree::path(&id)?, &document)?;
    Ok((String::new(), 0))
}

fn render_document(id: &str, width: usize) -> ResultValue<(String, i32)> {
    tree::validate_id(id)?;
    let document = read(id)?;
    Ok((render(&document, width)?, 0))
}

fn validate(document: &Document) -> ResultValue<()> {
    if document.version != 1 || document.r#type != "flow" {
        return Err((1, "unknown diagram type or version".into()));
    }
    validate_text("title", &document.title)?;
    if document.body.nodes.is_empty()
        || document.body.nodes.len() > MAX_ITEMS
        || document.body.edges.len() > MAX_ITEMS
    {
        return Err((
            1,
            format!("node or edge limit exceeded, or flow is empty (max {MAX_ITEMS})"),
        ));
    }
    let mut node_ids = HashSet::new();
    for node in &document.body.nodes {
        validate_text("node id", &node.id)?;
        validate_text("node label", &node.label)?;
        if !node_ids.insert(node.id.as_str()) {
            return Err((1, format!("duplicate node id: {}", node.id)));
        }
    }
    let mut edges = HashSet::new();
    for edge in &document.body.edges {
        validate_text("edge source", &edge.from)?;
        validate_text("edge target", &edge.to)?;
        if !node_ids.contains(edge.from.as_str()) || !node_ids.contains(edge.to.as_str()) {
            return Err((
                1,
                format!("edge endpoint does not exist: {} -> {}", edge.from, edge.to),
            ));
        }
        if edge.from == edge.to {
            return Err((1, format!("cycle detected: {} -> {}", edge.from, edge.to)));
        }
        if !edges.insert((edge.from.as_str(), edge.to.as_str())) {
            return Err((1, format!("duplicate edge: {} -> {}", edge.from, edge.to)));
        }
        if let Some(label) = edge.label.as_deref() {
            validate_text("edge label", label)?;
        }
    }
    topological_order(document).map(|_| ())
}

fn validate_text(field: &str, value: &str) -> ResultValue<()> {
    if value.trim().is_empty() || value.len() > MAX_TEXT || value.chars().any(char::is_control) {
        return Err((1, format!("required {field} is missing or too long")));
    }
    if value.contains(['✔', '⚠']) {
        return Err((
            1,
            format!("{field} contains width-ambiguous symbol; use ✓, ✗, ?, or ASCII instead"),
        ));
    }
    Ok(())
}

fn topological_order(document: &Document) -> ResultValue<Vec<&Node>> {
    let indices: HashMap<&str, usize> = document
        .body
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), index))
        .collect();
    let mut indegree = vec![0usize; document.body.nodes.len()];
    let mut outgoing = vec![Vec::new(); document.body.nodes.len()];
    document.body.edges.iter().for_each(|edge| {
        let from = indices[edge.from.as_str()];
        let to = indices[edge.to.as_str()];
        outgoing[from].push(to);
        indegree[to] += 1;
    });
    let mut ready = (0..indegree.len())
        .filter(|index| indegree[*index] == 0)
        .collect::<VecDeque<_>>();
    let mut ordered = Vec::with_capacity(document.body.nodes.len());
    while let Some(index) = ready.pop_front() {
        ordered.push(&document.body.nodes[index]);
        outgoing[index].iter().for_each(|target| {
            indegree[*target] -= 1;
            if indegree[*target] == 0 {
                ready.push_back(*target);
            }
        });
    }
    if ordered.len() != document.body.nodes.len() {
        return Err((1, "cycle detected in flow edges".into()));
    }
    Ok(ordered)
}

fn render(document: &Document, width: usize) -> ResultValue<String> {
    let order = topological_order(document)?;
    let (title_lines, title_wrapped) = wrap(&document.title, "", width)?;
    let mut lines = title_lines;
    let mut wrapped = title_wrapped;
    for node in order {
        let prefix = format!("[{}] ", node.id);
        let (label_lines, did_wrap) = wrap(&node.label, &prefix, width)?;
        wrapped |= did_wrap;
        lines.extend(label_lines);
        for edge in document
            .body
            .edges
            .iter()
            .filter(|edge| edge.from == node.id)
        {
            let suffix = edge
                .label
                .as_deref()
                .map(|label| format!(" ({label})"))
                .unwrap_or_default();
            let (edge_lines, did_wrap) = wrap(&format!("-> [{}]{suffix}", edge.to), "  ", width)?;
            wrapped |= did_wrap;
            lines.extend(edge_lines);
        }
    }
    if wrapped && UnicodeWidthStr::width("[折り返しあり]") <= width {
        lines.push("[折り返しあり]".into());
    }
    Ok(lines.join("\n") + "\n")
}

fn wrap(text: &str, prefix: &str, width: usize) -> ResultValue<(Vec<String>, bool)> {
    let prefix_width = UnicodeWidthStr::width(prefix);
    if prefix_width >= width {
        return Err((
            1,
            format!(
                "flow prefix needs {prefix_width} columns; increase --width to at least {}",
                prefix_width + 1
            ),
        ));
    }
    let available = width - prefix_width;
    let continuation = " ".repeat(prefix_width);
    let mut lines = Vec::new();
    let mut line = prefix.to_owned();
    let mut used = 0usize;
    let mut wrapped = false;
    for grapheme in UnicodeSegmentation::graphemes(text, true) {
        let grapheme_width = UnicodeWidthStr::width(grapheme);
        if used + grapheme_width > available && used > 0 {
            lines.push(line);
            line = continuation.clone();
            used = 0;
            wrapped = true;
        }
        if grapheme_width > available {
            return Err((1, "text grapheme exceeds available width".into()));
        }
        line.push_str(grapheme);
        used += grapheme_width;
    }
    lines.push(line);
    Ok((lines, wrapped))
}

fn read(id: &str) -> ResultValue<Document> {
    let path = tree::path(id)?;
    let metadata =
        fs::symlink_metadata(&path).map_err(|error| (1, format!("read diagram: {error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err((1, "diagram file must be a regular file".into()));
    }
    let bytes = fs::read(path).map_err(|error| (1, format!("read diagram: {error}")))?;
    let document: Document = serde_json::from_slice(&bytes)
        .map_err(|error| (1, format!("invalid diagram JSON: {error}")))?;
    validate(&document)?;
    Ok(document)
}
