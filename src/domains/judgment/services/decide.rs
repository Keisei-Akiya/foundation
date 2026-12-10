//! `foundation decide`: TypeSafe Jev, Foundry Microsoft-Decision, and OpenAI Decisions APIs.
//! 認証情報は環境変数（Microsoft は `az` も）からのみ読み、標準出力・標準エラーには出さない。

use crate::domains::judgment::clients::{az_entra_token, send};
use crate::domains::judgment::core::{
    build_openai, build_typesafe, checked_https_base, checked_openai_base, checked_typesafe_base,
    normalize_openai, parse_args, parse_spec, resolve_provider, validate_spec, MS_DEFAULT_MODEL,
    OPENAI_DEFAULT_BASE, OPENAI_DEFAULT_MODEL, TYPESAFE_DEFAULT_BASE, TYPESAFE_DEFAULT_MODEL,
    USAGE,
};
use crate::domains::judgment::repositories::{
    auth_env, codex_token, env, env_without_dotenv, openai_api_key, read_spec,
};
use crate::domains::judgment::schemes::{DryRun, Provider, RequestBody, Spec, Target};
use serde_json::Value;

const PROVIDER_ENV: &str = "FOUNDATION_DECIDE_PROVIDER";

pub fn run(args: &[String]) -> i32 {
    let opts = match parse_args(args, env_without_dotenv(PROVIDER_ENV).as_deref()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("foundation decide: {e}\n{USAGE}");
            return 2;
        }
    };
    let spec = match read_spec(&opts.spec).and_then(|raw| parse_spec(&raw)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("foundation decide: {e}");
            return 2;
        }
    };
    let t = match target(opts.provider, opts.model.as_deref(), &spec, opts.dry_run) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("foundation decide: {e}");
            return 2;
        }
    };
    if opts.dry_run {
        let dry_run = DryRun {
            body: &t.body,
            method: "POST",
            url: &t.url,
        };
        println!("{}", serde_json::to_string_pretty(&dry_run).unwrap());
        return 0;
    }
    match send(&t, opts.timeout) {
        Ok(text) => {
            match serde_json::from_str::<Value>(&text) {
                Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap()),
                Err(_) => println!("{text}"),
            }
            0
        }
        Err(e) => {
            let e = if opts.provider == Provider::OpenAiCodex && e.contains("HTTP 401") {
                format!("{e}; access token may be expired; run codex to refresh the sign-in")
            } else {
                e
            };
            eprintln!("foundation decide: {e}");
            1
        }
    }
}

/// Send a generic decision spec using the configured provider and normalize OpenAI answers.
pub fn communicate(spec: &Spec, timeout: u64) -> Result<(String, Value), String> {
    validate_spec(spec)?;
    let provider = resolve_provider(None, env_without_dotenv(PROVIDER_ENV).as_deref())?;
    let target = target(provider, None, spec, false)?;
    let text = send(&target, timeout)?;
    let is_openai = matches!(provider, Provider::OpenAi | Provider::OpenAiCodex);
    let parsed = serde_json::from_str::<Value>(&text);
    let usage = parsed
        .as_ref()
        .ok()
        .and_then(|response| response.get("usage"))
        .cloned()
        .unwrap_or(Value::Null);
    let result = if is_openai {
        let response =
            parsed.map_err(|error| format!("OpenAI decision response is not JSON: {error}"))?;
        serde_json::to_string(&normalize_openai(spec, response)?).map_err(|e| e.to_string())?
    } else {
        text
    };
    Ok((result, usage))
}

fn target(
    provider: Provider,
    model: Option<&str>,
    spec: &Spec,
    dry_run: bool,
) -> Result<Target, String> {
    match provider {
        Provider::TypeSafe => {
            target_typesafe(spec, model.unwrap_or(TYPESAFE_DEFAULT_MODEL), dry_run)
        }
        Provider::Microsoft => target_microsoft(spec, model.unwrap_or(MS_DEFAULT_MODEL), dry_run),
        Provider::OpenAi => {
            target_openai(spec, model.unwrap_or(OPENAI_DEFAULT_MODEL), dry_run, false)
        }
        Provider::OpenAiCodex => {
            target_openai(spec, model.unwrap_or(OPENAI_DEFAULT_MODEL), dry_run, true)
        }
    }
}

fn target_openai(spec: &Spec, model: &str, dry_run: bool, codex: bool) -> Result<Target, String> {
    let body = build_openai(spec, model);
    let endpoint =
        checked_openai_base(&env("OPENAI_BASE_URL").unwrap_or_else(|| OPENAI_DEFAULT_BASE.into()))?;
    let token = if codex {
        if dry_run {
            String::new()
        } else {
            codex_token()?
        }
    } else {
        openai_api_key(dry_run)?
    };
    Ok(Target {
        url: format!("{endpoint}/v1/decisions"),
        auth_header: ("Authorization", format!("Bearer {token}")),
        body: RequestBody::OpenAi(body),
    })
}

/// Foundry の Microsoft-Decision。本文は Jev と同形で、URL と Entra ID の Bearer だけが違う。
fn target_microsoft(spec: &Spec, model: &str, dry_run: bool) -> Result<Target, String> {
    let body = build_typesafe(spec, model);
    let endpoint = env("MS_DECISION_ENDPOINT").ok_or("MS_DECISION_ENDPOINT is not set")?;
    let endpoint = checked_https_base(&endpoint, "MS_DECISION_ENDPOINT")?;
    let token = if dry_run {
        String::new()
    } else {
        entra_token()?
    };
    Ok(Target {
        url: format!("{endpoint}/providers/microsoft/v1/systemone"),
        auth_header: ("Authorization", format!("Bearer {token}")),
        body: RequestBody::TypeSafe(body),
    })
}

/// AZURE_ENTRA_TOKEN があればそれを使い、無ければ `az` で取る。
fn entra_token() -> Result<String, String> {
    match env("AZURE_ENTRA_TOKEN") {
        Some(token) => Ok(token),
        None => az_entra_token(),
    }
}

fn target_typesafe(spec: &Spec, model: &str, dry_run: bool) -> Result<Target, String> {
    let body = build_typesafe(spec, model);
    let endpoint = checked_typesafe_base(
        &env("TYPESAFE_BASE_URL").unwrap_or_else(|| TYPESAFE_DEFAULT_BASE.into()),
    )?;
    let key = match auth_env(&["TYPESAFE_API_KEY"]) {
        Some((_, key)) => key,
        None if dry_run => String::new(),
        None => return Err("TYPESAFE_API_KEY is not set".into()),
    };
    Ok(Target {
        url: format!("{}/v1/systemone", endpoint.trim_end_matches('/')),
        auth_header: ("Authorization", format!("Bearer {key}")),
        body: RequestBody::TypeSafe(body),
    })
}
