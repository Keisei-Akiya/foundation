//! Opt-in desktop notifications on macOS and WSL; Linux is intentionally a no-op.
use crate::domains::notify::clients::spawn;
use crate::domains::notify::core::command_for;
use crate::domains::notify::repositories::{enabled, is_wsl};
use crate::shared::schemes::HookPayload;

pub fn run(_payload: &HookPayload) {
    if !enabled() {
        return;
    }
    let os = match std::env::consts::OS {
        "macos" => "macos",
        "linux" => "linux",
        _ => "other",
    };
    let Some((program, args)) = command_for(os, is_wsl()) else {
        return;
    };
    spawn(&program, &args);
}
