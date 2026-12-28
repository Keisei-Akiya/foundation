use std::io::Write;

mod domains;
mod shared;

use domains::diagram::services::diagram;
use domains::guardrail::services::{
    check_console_log, config_protection, doc_warning, format_typecheck, gateguard, hookify,
    preflight, push_rebase, stop_hookify, worktrunk_guard,
};
use domains::input::services::{focus, intake_hint};
use domains::judgment::services::{approval_bridge, decide};
use domains::notify::services::desktop_notify;
use domains::release::services::{update, version};
use domains::secrets::services::secrets_env;
use domains::session::services::{
    compact_summary, evaluate_session, lifecycle, post_async, prompt_submit, session_end,
    session_hooks, suggest_compact,
};
use domains::telemetry::services::{
    cost_tracker, governance_capture, mcp_health, observe, post_observer,
};
use domains::wiki_search::services::wiki_search;
use shared::{hook_ids, schemes::HookPayload, stdin::input};

fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    if all.first().map(String::as_str) == Some("version") {
        std::process::exit(version::run(&all[1..]));
    }
    if all.first().map(String::as_str) == Some("update") {
        std::process::exit(update::run(&all[1..]));
    }
    if all.first().map(String::as_str) == Some("decide") {
        std::process::exit(decide::run(&all[1..]));
    }
    if all.first().map(String::as_str) == Some("secrets-env") {
        std::process::exit(secrets_env::run(&all[1..]));
    }
    if all.first().map(String::as_str) == Some("approval-bridge") {
        std::process::exit(approval_bridge::run(&all[1..]));
    }
    if all.first().map(String::as_str) == Some("intake-hint") {
        std::process::exit(intake_hint::run(&all[1..]));
    }
    if all.first().map(String::as_str) == Some("focus") {
        std::process::exit(focus::run(&all[1..]));
    }
    if all.first().map(String::as_str) == Some("wiki-search") {
        std::process::exit(wiki_search::run(&all[1..]));
    }
    if all.len() == 1 && all[0] == "reply-diagrams" {
        std::process::exit(diagram::run(&["reply".to_owned()]));
    }
    if all.first().map(String::as_str) == Some("diagram") {
        std::process::exit(diagram::run(&all[1..]));
    }
    if all.first().map(String::as_str) == Some("cost-report") && all.len() == 1 {
        cost_tracker::report();
        return;
    }
    let mut args = all.into_iter();
    let command = args.next().unwrap_or_default();
    if args.next().is_some() || hook_ids::find_by_subcommand(&command).is_none() {
        eprintln!(
            "usage: foundation <config-protection|preflight|hookify|post-observer|lifecycle|worktrunk-guard|push-rebase|decide|approval-bridge|intake-hint|focus|wiki-search|diagram|version|update [--check|--version X.Y.Z] [--hermes-home DIR]>"
        );
        std::process::exit(2);
    }
    let Some(payload) = input().map(|raw| HookPayload::parse(&raw)) else {
        if command == "worktrunk-guard" {
            println!(
                "{}",
                serde_json::json!({"action":"block","message":"Git branch policy hook could not parse its input."})
            );
        }
        return;
    };
    match command.as_str() {
        "config-protection" => config_protection::run_config_protection(&payload),
        "preflight" => preflight::preflight(&payload),
        "hookify" => hookify::hookify(&payload),
        "post-observer" => post_observer::post_observer(&payload),
        "lifecycle" => lifecycle::lifecycle(&payload),
        "session-hooks" => session_hooks::run(&payload),
        "governance-capture" => governance_capture::run(&payload),
        "observe" => observe::run(&payload),
        "prompt-submit" => prompt_submit::run(&payload),
        "doc-warning" | "doc-file-warning" => doc_warning::run(&payload),
        "suggest-compact" => suggest_compact::run(&payload),
        "stop-hookify" => stop_hookify::run(&payload),
        "check-console-log" => check_console_log::run(&payload),
        "format-typecheck" => format_typecheck::run(&payload),
        "session-end" => session_end::run(&payload),
        "evaluate-session" => evaluate_session::run(&payload),
        "cost-tracker" => cost_tracker::run(&payload),
        "desktop-notify" => desktop_notify::run(&payload),
        "mcp-health" => mcp_health::run(&payload),
        "gateguard" => gateguard::run(&payload),
        "worktrunk-guard" => worktrunk_guard::run(&payload),
        "push-rebase" => push_rebase::run(&payload),
        "post-async" => post_async::run(&payload),
        "compact-summary" => compact_summary::run(&payload),
        _ => unreachable!(),
    }
    let _ = std::io::stdout().flush();
}
