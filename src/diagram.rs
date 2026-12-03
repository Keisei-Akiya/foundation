use std::env;

mod checklist;
mod flow;
mod form;
mod management;
mod numeric;
mod quadrant;
mod sequence;
mod table;
mod timeline;
mod tree;

pub fn run(args: &[String]) -> i32 {
    let _lock = match write_id(args) {
        Some(id) => {
            if let Err((code, message)) = tree::validate_id(id) {
                eprintln!("{message}");
                return code;
            }
            if let Err((code, message)) = tree::path(id) {
                eprintln!("{message}");
                return code;
            }
            match tree::acquire_write_lock(id) {
                Ok(lock) => Some(lock),
                Err((code, message)) => {
                    eprintln!("{message}");
                    return code;
                }
            }
        }
        None => None,
    };
    let result = match args.first().map(String::as_str) {
        None => management::run(&[]),
        Some("manage") => management::run(args.get(1..).unwrap_or_default()),
        Some("checklist") => checklist::run(args),
        Some("flow") => flow::run(args),
        Some("form") => form::run(args),
        Some("numeric") => numeric::run(args),
        Some("quadrant") => quadrant::run(args),
        Some("sequence") => sequence::run(args),
        Some("table") => table::run(args),
        Some("timeline") => timeline::run(args),
        _ => tree::run(args),
    };
    match result {
        Ok((output, code)) => {
            if !output.is_empty() {
                println!("{output}");
            }
            code
        }
        Err((code, message)) => {
            if !message.is_empty() {
                eprintln!("{message}");
            }
            code
        }
    }
}

fn write_id(args: &[String]) -> Option<&str> {
    let kind = args.first()?.as_str();
    let operation = args.get(1)?.as_str();
    let id = args.get(2)?.as_str();
    let is_write = match (kind, operation) {
        ("form", "create" | "add" | "answer") => true,
        ("tree", "create") => {
            args.len() == 9
                && args[3] == "--title"
                && args[5] == "--root-id"
                && args[7] == "--root-label"
        }
        ("tree", "add" | "set") => {
            args.len() == 9 && args[3] == "--id" && args[5] == "--parent" && args[7] == "--label"
        }
        ("tree", "remove") => args.len() == 4,
        ("flow", "create") => {
            args.len() == 9
                && args[3] == "--title"
                && args[5] == "--node-id"
                && args[7] == "--node-label"
        }
        ("flow", "node-add" | "node-set") => {
            args.len() == 7 && args[3] == "--id" && args[5] == "--label"
        }
        ("flow", "node-remove") => args.len() == 4,
        ("flow", "edge-add" | "edge-remove") => {
            (args.len() == 7
                || (operation == "edge-add" && args.len() == 8 && args[7].starts_with("--label=")))
                && args[3] == "--from"
                && args[5] == "--to"
        }
        ("sequence", "create") => {
            args.len() == 7 && args[3] == "--title" && args[5] == "--participant"
        }
        ("sequence", "participant-add" | "participant-remove" | "event-remove")
        | ("timeline", "event-remove") => args.len() == 4,
        ("sequence", "event-add" | "event-set") => {
            args.len() == 10
                && args[3] == "--id"
                && args[5] == "--from"
                && args[7] == "--to"
                && args[9].starts_with("--message=")
        }
        ("timeline", "event-add" | "event-set") => {
            args.len() == 8
                && args[3] == "--id"
                && args[5] == "--date"
                && args[7].starts_with("--label=")
        }
        ("numeric", "create") => {
            args.len() == 13
                && args[3] == "--kind"
                && args[5] == "--title"
                && args[7] == "--min"
                && args[9] == "--max"
                && args[11] == "--unit"
        }
        ("numeric", "add") => {
            args.len() == 9
                && args[3] == "--point-id"
                && args[5] == "--label"
                && args[7] == "--value"
        }
        ("numeric", "set") => args.len() >= 7 && args[3] == "--point-id",
        ("numeric", "remove") => args.len() == 4,
        ("quadrant", "create") => {
            args.len() == 9
                && args[3] == "--title"
                && args[5] == "--x-label"
                && args[7] == "--y-label"
        }
        ("quadrant", "add" | "set") => {
            args.len() == 11
                && args[3] == "--id"
                && args[5] == "--label"
                && args[7] == "--x"
                && args[9] == "--y"
        }
        ("quadrant", "remove") => args.len() == 4,
        ("checklist" | "timeline", "create") => args.len() == 5 && args[3] == "--title",
        ("checklist", "add" | "set") => {
            args.len() == 7 && args[3] == "--item-id" && args[5] == "--label"
        }
        ("checklist", "remove") => args.len() == 4,
        ("checklist", "check") => {
            args.len() == 5 && matches!(args[4].as_str(), "checked" | "unchecked")
        }
        ("table", "create") => {
            args.len() == 9
                && args[3] == "--title"
                && args[5] == "--column-id"
                && args[7] == "--column-label"
        }
        ("table", "column-add" | "column-set") => {
            args.len() == 7 && args[3] == "--id" && args[5] == "--label"
        }
        ("table", "column-remove" | "row-remove") => args.len() == 4,
        ("table", "row-add" | "row-set") => {
            args.len() >= 9
                && args[3] == "--id"
                && args[5] == "--label"
                && (args.len() - 7).is_multiple_of(2)
                && args[7..]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .all(|pair| pair[0] == "--cell")
        }
        _ => false,
    };
    is_write.then_some(id)
}

pub(crate) fn home() -> Result<std::path::PathBuf, (i32, String)> {
    env::var_os("HERMES_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or((1, "HERMES_HOME must be an absolute path".into()))
}
