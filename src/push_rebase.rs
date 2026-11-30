use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::worktrunk_guard::{basename, command_segments, git_subcommand, skip_prefix};

const REMOTE: &str = "origin";
const SHARED_BRANCHES: &[&str] = &["main", "master", "develop", "trunk"];
const SKIP_FLAGS: &[&str] = &[
    "--delete",
    "-d",
    "--mirror",
    "--all",
    "--dry-run",
    "-n",
    "--tags",
    "--prune",
];

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Allow,
    Block(String),
    Modify(String),
}

struct Push<'a> {
    tokens: &'a [String],
    position: usize,
    rest: &'a [String],
}

struct Git {
    dir: PathBuf,
}

impl Git {
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true")
            .env("LC_ALL", "C")
            .output()
            .map_err(|error| format!("git {}: {error}", args.join(" ")))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        Err(format!("git {}: {}", args.join(" "), detail.trim()))
    }

    fn ok(&self, args: &[&str]) -> bool {
        self.run(args).is_ok()
    }
}

/// Finds the only `git push` segment. `Err` means push is chained with other commands.
fn find_push(segments: &[Vec<String>]) -> Result<Option<Push<'_>>, ()> {
    let pushes: Vec<Push> = segments
        .iter()
        .filter_map(|tokens| {
            let index = skip_prefix(tokens);
            let executable = basename(tokens.get(index)?).to_ascii_lowercase();
            if executable != "git" && executable != "git.exe" {
                return None;
            }
            let (subcommand, rest) = git_subcommand(&tokens[index + 1..])?;
            (subcommand == "push").then(|| Push {
                tokens,
                position: tokens.len() - rest.len() - 1,
                rest,
            })
        })
        .collect();
    match (pushes.len(), segments.len()) {
        (0, _) => Ok(None),
        (1, 1) => Ok(pushes.into_iter().next()),
        _ => Err(()),
    }
}

/// Returns the directory given by the last `git -C <dir>` before the subcommand.
fn git_dir_option(push: &Push) -> Option<String> {
    let globals = &push.tokens[..push.position];
    let start = globals
        .iter()
        .position(|token| basename(token).eq_ignore_ascii_case("git"))?;
    globals[start + 1..]
        .windows(2)
        .filter(|pair| pair[0] == "-C")
        .map(|pair| pair[1].clone())
        .next_back()
}

/// True when the push targets origin and the current branch with no custom refspec or mode.
fn is_plain_push(rest: &[String]) -> bool {
    if rest
        .iter()
        .any(|arg| SKIP_FLAGS.contains(&arg.as_str()) || arg.starts_with("--force") || arg == "-f")
    {
        return false;
    }
    let positional: Vec<&String> = rest.iter().filter(|arg| !arg.starts_with('-')).collect();
    match positional.as_slice() {
        [] => true,
        [remote] => remote.as_str() == REMOTE,
        [remote, refspec] => {
            remote.as_str() == REMOTE && (refspec.as_str() == "HEAD" || !refspec.contains(':'))
        }
        _ => false,
    }
}

fn remote_default(git: &Git) -> Option<String> {
    git.run(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .ok()
        .or_else(|| {
            ["origin/main", "origin/master"]
                .iter()
                .find(|name| git.ok(&["rev-parse", "--verify", "--quiet", name]))
                .map(|name| (*name).to_owned())
        })
}

/// Picks the remote branch that HEAD diverged from most recently.
fn find_base(git: &Git, branch: &str, default: Option<&str>) -> Option<String> {
    let own = format!("{REMOTE}/{branch}");
    let head = git.run(&["rev-parse", "HEAD"]).ok()?;
    let refs = git
        .run(&[
            "for-each-ref",
            "--format=%(refname:short)",
            "refs/remotes/origin",
        ])
        .ok()?;
    let mut candidates: Vec<(usize, bool, String)> = refs
        .lines()
        .map(str::trim)
        .filter(|name| *name != REMOTE && *name != "origin/HEAD" && *name != own)
        .filter_map(|name| {
            let tip = git.run(&["rev-parse", name]).ok()?;
            let descends = git.ok(&["merge-base", "--is-ancestor", "HEAD", name]);
            if descends && tip != head {
                return None;
            }
            let ahead: usize = git
                .run(&["rev-list", "--count", &format!("{name}..HEAD")])
                .ok()?
                .parse()
                .ok()?;
            Some((ahead, default != Some(name), name.to_owned()))
        })
        .collect();
    candidates.sort();
    candidates.into_iter().next().map(|(_, _, name)| name)
}

fn shell_quote(word: &str) -> String {
    let safe = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-./=:@%+,".contains(c));
    if safe {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

fn rewrite(push: &Push, extra: Option<&str>, notice: &str) -> String {
    let mut tokens: Vec<String> = push.tokens[..=push.position].to_vec();
    tokens.extend(extra.map(str::to_owned));
    tokens.extend(push.rest.iter().cloned());
    let command = tokens
        .iter()
        .map(|token| shell_quote(token))
        .collect::<Vec<_>>()
        .join(" ");
    format!("echo {} >&2 && {command}", shell_quote(notice))
}

fn rebase_and_prepare(git: &Git, push: &Push) -> Decision {
    let Ok(branch) = git.run(&["symbolic-ref", "--short", "-q", "HEAD"]) else {
        return Decision::Allow;
    };
    if git.run(&["remote", "get-url", REMOTE]).is_err() {
        return Decision::Allow;
    }
    if let Err(error) = git.run(&["fetch", REMOTE]) {
        return Decision::Block(format!(
            "push 前の fetch に失敗したため push を止めた。 {error}"
        ));
    }
    let default = remote_default(git);
    let default_short = default
        .as_deref()
        .and_then(|name| name.strip_prefix("origin/"));
    if SHARED_BRANCHES.contains(&branch.as_str()) || default_short == Some(branch.as_str()) {
        return Decision::Allow;
    }
    let Some(base) = find_base(git, &branch, default.as_deref()) else {
        return Decision::Allow;
    };
    if git.run(&["status", "--porcelain", "--untracked-files=no"]) != Ok(String::new()) {
        return Decision::Block(format!(
            "未コミットの変更があり、{base} へ rebase できない。コミットか stash してから push する。"
        ));
    }
    let before = git.run(&["rev-parse", "HEAD"]).unwrap_or_default();
    if !git.ok(&["merge-base", "--is-ancestor", &base, "HEAD"]) {
        if let Err(error) = git.run(&["rebase", &base]) {
            let _ = git.run(&["rebase", "--abort"]);
            return Decision::Block(format!(
                "{base} への rebase が衝突したため中止し、元の状態へ戻した。手動で解決してから push する。 {error}"
            ));
        }
    }
    let after = git.run(&["rev-parse", "HEAD"]).unwrap_or_default();
    if before == after {
        return Decision::Allow;
    }
    let own = format!("{REMOTE}/{branch}");
    let diverged = git
        .run(&["rev-parse", "--verify", "--quiet", &own])
        .ok()
        .filter(|_| !git.ok(&["merge-base", "--is-ancestor", &own, "HEAD"]));
    let lease = diverged.map(|sha| format!("--force-with-lease={branch}:{sha}"));
    let notice = match &lease {
        Some(_) => format!("foundation push-rebase: {base} へ rebase した。履歴が変わったため --force-with-lease で push する。"),
        None => format!("foundation push-rebase: {base} へ rebase した。"),
    };
    Decision::Modify(rewrite(push, lease.as_deref(), &notice))
}

fn decide(payload: &Value) -> Decision {
    let profile = payload.get("profile");
    if (profile.is_some() && profile.and_then(Value::as_str) != Some("default"))
        || payload.get("tool_name").and_then(Value::as_str) != Some("terminal")
    {
        return Decision::Allow;
    }
    let input = payload.get("tool_input").or_else(|| payload.get("args"));
    let Some(command) = input
        .and_then(|value| value.get("command"))
        .and_then(Value::as_str)
    else {
        return Decision::Allow;
    };
    let Some(segments) = command_segments(command) else {
        return Decision::Allow;
    };
    let push = match find_push(&segments) {
        Ok(Some(push)) => push,
        Ok(None) => return Decision::Allow,
        Err(()) => {
            return Decision::Block(
                "git push は他のコマンドと連結せず、単独のコマンドで実行する。push 前に origin の base へ rebase するため。".to_owned(),
            )
        }
    };
    if !is_plain_push(push.rest) {
        return Decision::Allow;
    }
    let workdir = input
        .and_then(|value| value.get("workdir"))
        .and_then(Value::as_str)
        .or_else(|| payload.get("cwd").and_then(Value::as_str))
        .unwrap_or(".");
    let dir = match git_dir_option(&push) {
        Some(option) => Path::new(workdir).join(option),
        None => PathBuf::from(workdir),
    };
    rebase_and_prepare(&Git { dir }, &push)
}

/// Prints the decision using the hook's stable JSON protocol.
pub fn run(payload: &Value) {
    match decide(payload) {
        Decision::Allow => println!("{{}}"),
        Decision::Block(message) => println!("{}", json!({"action":"block","message":message})),
        Decision::Modify(command) => {
            println!("{}", json!({"action":"modify","args":{"command":command}}))
        }
    }
}
