use std::{
    env, fs,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
};

use crate::domains::secrets::{
    clients::list_secrets,
    core::{parse_manifest, resolve},
};

const USAGE: &str = "usage: foundation secrets-env exec [--manifest FILE] -- <command> [args...]";

struct Cli {
    manifest: Option<PathBuf>,
    command: Vec<String>,
}

fn parse_args(args: &[String]) -> Result<Cli, String> {
    match args.split_first() {
        Some((first, rest)) if first == "exec" => {
            let (opts, command) = match rest.iter().position(|a| a == "--") {
                Some(i) => (&rest[..i], rest[i + 1..].to_vec()),
                None => return Err("missing `--` before command".into()),
            };
            let manifest = match opts {
                [] => None,
                [flag, path] if flag == "--manifest" => Some(PathBuf::from(path)),
                _ => return Err("unknown option".into()),
            };
            if command.is_empty() {
                return Err("missing command".into());
            }
            Ok(Cli { manifest, command })
        }
        _ => Err("unknown subcommand".into()),
    }
}

fn home() -> Result<PathBuf, String> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME is not set".to_string())
}

fn token() -> Result<String, String> {
    if let Ok(token) = env::var("BWS_ACCESS_TOKEN") {
        return Ok(token);
    }
    let path = home()?.join(".config/hermes-bws/token");
    let mode = fs::metadata(&path)
        .map_err(|e| format!("could not read {}: {e}", path.display()))?
        .permissions()
        .mode();
    if mode & 0o077 != 0 {
        return Err(format!(
            "{} must not be group/other accessible",
            path.display()
        ));
    }
    fs::read_to_string(&path)
        .map(|t| t.trim().to_string())
        .map_err(|e| format!("could not read {}: {e}", path.display()))
}

fn bws_bin() -> Result<String, String> {
    match env::var("FOUNDATION_BWS_BIN") {
        Ok(p) if Path::new(&p).is_absolute() => Ok(p),
        Ok(_) => Err("FOUNDATION_BWS_BIN must be an absolute path".to_string()),
        Err(_) => Ok("bws".to_string()),
    }
}

fn load(cli: &Cli) -> Result<Vec<(String, String)>, String> {
    let manifest_path = match &cli.manifest {
        Some(p) => p.clone(),
        None => home()?.join(".config/foundation/secrets-env"),
    };
    let text = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("could not read {}: {e}", manifest_path.display()))?;
    let manifest = parse_manifest(&text)?;
    resolve(&manifest, &list_secrets(&bws_bin()?, &token()?)?)
}

pub fn run(args: &[String]) -> i32 {
    let cli = match parse_args(args) {
        Ok(cli) => cli,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            return 2;
        }
    };
    let pairs = match load(&cli) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("secrets-env: {e}");
            return 1;
        }
    };
    let err = Command::new(&cli.command[0])
        .args(&cli.command[1..])
        .envs(pairs)
        .env_remove("BWS_ACCESS_TOKEN")
        .exec();
    eprintln!("secrets-env: could not exec {}: {err}", cli.command[0]);
    127
}
