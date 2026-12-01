use std::env;

mod checklist;
mod quadrant;
mod table;
mod tree;

pub fn run(args: &[String]) -> i32 {
    let _lock = match args.get(2).and_then(|id| tree::acquire_write_lock(id).ok()) {
        Some(lock) => Some(lock),
        None if args.get(2).is_some() => {
            eprintln!(
                "diagram write lock is held or unavailable; retry after the active writer finishes"
            );
            return 1;
        }
        None => None,
    };
    let result = match args.first().map(String::as_str) {
        Some("checklist") => checklist::run(args),
        Some("quadrant") => quadrant::run(args),
        Some("table") => table::run(args),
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

pub(crate) fn home() -> Result<std::path::PathBuf, (i32, String)> {
    env::var_os("HERMES_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or((1, "HERMES_HOME must be an absolute path".into()))
}
