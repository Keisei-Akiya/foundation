use regex::Regex;

use crate::shared::schemes::{block, HookPayload};
use crate::shared::stdout::emit;

const SHELLS: &[&str] = &[
    "terminal",
    "bash",
    "Bash",
    "powershell",
    "PowerShell",
    "powershell_tool",
    "pwsh",
];

pub fn preflight(payload: &HookPayload) {
    let Some(name) = payload.tool_name.as_deref() else {
        return;
    };
    let Some(args) = payload.input() else {
        return;
    };
    let command = if SHELLS.contains(&name) {
        args.command.as_deref().unwrap_or("")
    } else {
        ""
    };
    if Regex::new(r"(?i)\bgit\s+commit\b[^\n]*--no-verify\b")
        .unwrap()
        .is_match(command)
    {
        emit(&block("Preflight block: detected literal git commit --no-verify; shell syntax and git hook-redirect variants are not covered."));
        return;
    }
    if ["powershell", "powershell_tool", "pwsh"].contains(&name.to_ascii_lowercase().as_str()) {
        let destructive = Regex::new(r"(?i)\b(Remove-Item|Clear-Content|Stop-Process|Format-Volume|Remove-Partition)\b|\b(?:Remove-Item|del|erase)\b[^\n]*-Recurse[^\n]*-Force").unwrap();
        if destructive.is_match(command) {
            emit(&block("Potentially destructive PowerShell operation; review target and rollback before retrying."));
        }
    }
}
