use std::path::{Path, PathBuf};

use crate::domains::telemetry::core::observation::{
    signals, EDIT_TOOLS, MAX_SOURCE_BYTES, WEB_EXTENSIONS,
};
use crate::domains::telemetry::repositories::read_small_file;
use crate::shared::schemes::HookPayload;

pub fn post_observer(payload: &HookPayload) {
    if payload.non_object.is_some()
        || payload.hook_event_name.as_deref() != Some("post_tool_call")
        || !EDIT_TOOLS.contains(&payload.tool_name.as_deref().unwrap_or(""))
    {
        return;
    }
    let Some(args) = payload.tool_input.as_ref() else {
        return;
    };
    let Some(raw) = args.file_path.as_deref().or(args.path.as_deref()) else {
        return;
    };
    let cwd = payload.cwd.as_deref().unwrap_or(".");
    let path = if Path::new(raw).is_absolute() {
        PathBuf::from(raw)
    } else {
        Path::new(cwd).join(raw)
    };
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !WEB_EXTENSIONS.contains(&ext.as_str()) {
        return;
    }
    let Some(source) = read_small_file(&path, MAX_SOURCE_BYTES) else {
        return;
    };
    let found = signals(&source);
    if !found.is_empty() {
        eprintln!(
            "Post-edit warning: {} in {}",
            found.join(", "),
            path.display()
        );
    }
}
