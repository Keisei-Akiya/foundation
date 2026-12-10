use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::worktrunk_guard::{basename, command_segments, git_subcommand, skip_prefix};

const REMOTE: &str = "origin";
const CHAINED_PUSH: &str = "git push は他のコマンドと連結せず、単独のコマンドで実行する。push 前に origin の base へ rebase するため。";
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

/// A remote ref that HEAD could be rebased onto. Field order is the ranking order.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Candidate {
    ahead: usize,
    non_default: bool,
    name: String,
}

fn is_candidate_name(name: &str, own: &str) -> bool {
    name != REMOTE && name != "origin/HEAD" && name != own
}

/// Picks the candidate HEAD diverged from most recently, preferring the default branch on ties.
fn pick_base(candidates: impl IntoIterator<Item = Candidate>) -> Option<String> {
    candidates.into_iter().min().map(|candidate| candidate.name)
}

fn measure(git: &Git, name: &str, head: &str, default: Option<&str>) -> Option<Candidate> {
    let tip = git.run(&["rev-parse", name]).ok()?;
    let ref_is_ahead = tip != head && git.ok(&["merge-base", "--is-ancestor", "HEAD", name]);
    if ref_is_ahead {
        return None;
    }
    let ahead = git
        .run(&["rev-list", "--count", &format!("{name}..HEAD")])
        .ok()?
        .parse()
        .ok()?;
    Some(Candidate {
        ahead,
        non_default: default != Some(name),
        name: name.to_owned(),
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
    let candidates = refs
        .lines()
        .map(str::trim)
        .filter(|name| is_candidate_name(name, &own))
        .filter_map(|name| measure(git, name, &head, default));
    pick_base(candidates)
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

fn is_shared_branch(branch: &str, default_branch: Option<&str>) -> bool {
    SHARED_BRANCHES.contains(&branch) || default_branch == Some(branch)
}

/// `--force-with-lease` pinned to the remote tip we saw, only when that tip is not in our history.
fn lease_flag(branch: &str, diverged_remote_tip: Option<&str>) -> Option<String> {
    diverged_remote_tip.map(|sha| format!("--force-with-lease={branch}:{sha}"))
}

fn notice(base: &str, leased: bool) -> String {
    if leased {
        format!("foundation push-rebase: {base} へ rebase した。履歴が変わったため --force-with-lease で push する。")
    } else {
        format!("foundation push-rebase: {base} へ rebase した。")
    }
}

/// `Err` carries a decision that ends the flow early.
type Early<T> = Result<T, Decision>;

fn current_branch(git: &Git) -> Early<String> {
    git.run(&["symbolic-ref", "--short", "-q", "HEAD"])
        .map_err(|_| Decision::Allow)
}

fn require_remote(git: &Git) -> Early<()> {
    git.run(&["remote", "get-url", REMOTE])
        .map(drop)
        .map_err(|_| Decision::Allow)
}

fn fetch(git: &Git) -> Early<()> {
    git.run(&["fetch", REMOTE]).map(drop).map_err(|error| {
        Decision::Block(format!(
            "push 前の fetch に失敗したため push を止めた。 {error}"
        ))
    })
}

fn require_clean(git: &Git, base: &str) -> Early<()> {
    match git.run(&["status", "--porcelain", "--untracked-files=no"]) {
        Ok(status) if status.is_empty() => Ok(()),
        _ => Err(Decision::Block(format!(
            "未コミットの変更があり、{base} へ rebase できない。コミットか stash してから push する。"
        ))),
    }
}

fn rebase_onto(git: &Git, base: &str) -> Early<()> {
    if git.ok(&["merge-base", "--is-ancestor", base, "HEAD"]) {
        return Ok(());
    }
    git.run(&["rebase", base]).map(drop).map_err(|error| {
        let _ = git.run(&["rebase", "--abort"]);
        Decision::Block(format!(
            "{base} への rebase が衝突したため中止し、元の状態へ戻した。手動で解決してから push する。 {error}"
        ))
    })
}

fn head(git: &Git) -> String {
    git.run(&["rev-parse", "HEAD"]).unwrap_or_default()
}

fn diverged_remote_tip(git: &Git, branch: &str) -> Option<String> {
    let own = format!("{REMOTE}/{branch}");
    git.run(&["rev-parse", "--verify", "--quiet", &own])
        .ok()
        .filter(|_| !git.ok(&["merge-base", "--is-ancestor", &own, "HEAD"]))
}

fn prepare(git: &Git, push: &Push) -> Early<Decision> {
    let branch = current_branch(git)?;
    require_remote(git)?;
    fetch(git)?;
    let default = remote_default(git);
    let default_branch = default
        .as_deref()
        .and_then(|name| name.strip_prefix("origin/"));
    if is_shared_branch(&branch, default_branch) {
        return Ok(Decision::Allow);
    }
    let base = find_base(git, &branch, default.as_deref()).ok_or(Decision::Allow)?;
    require_clean(git, &base)?;
    let before = head(git);
    rebase_onto(git, &base)?;
    if head(git) == before {
        return Ok(Decision::Allow);
    }
    let lease = lease_flag(&branch, diverged_remote_tip(git, &branch).as_deref());
    let command = rewrite(push, lease.as_deref(), &notice(&base, lease.is_some()));
    Ok(Decision::Modify(command))
}

struct Request<'a> {
    command: &'a str,
    workdir: &'a str,
}

/// `None` when the payload is not a terminal call of the default profile.
fn parse_request(payload: &Value) -> Option<Request<'_>> {
    let other_profile = payload
        .get("profile")
        .is_some_and(|profile| profile.as_str() != Some("default"));
    let is_terminal = payload.get("tool_name").and_then(Value::as_str) == Some("terminal");
    if other_profile || !is_terminal {
        return None;
    }
    let input = payload.get("tool_input").or_else(|| payload.get("args"))?;
    let command = input.get("command").and_then(Value::as_str)?;
    let workdir = input
        .get("workdir")
        .and_then(Value::as_str)
        .or_else(|| payload.get("cwd").and_then(Value::as_str))
        .unwrap_or(".");
    Some(Request { command, workdir })
}

fn push_dir(workdir: &str, push: &Push) -> PathBuf {
    match git_dir_option(push) {
        Some(option) => Path::new(workdir).join(option),
        None => PathBuf::from(workdir),
    }
}

fn decide(payload: &Value) -> Decision {
    let Some(request) = parse_request(payload) else {
        return Decision::Allow;
    };
    let Some(segments) = command_segments(request.command) else {
        return Decision::Allow;
    };
    match find_push(&segments) {
        Ok(None) => Decision::Allow,
        Err(()) => Decision::Block(CHAINED_PUSH.to_owned()),
        Ok(Some(push)) if !is_plain_push(push.rest) => Decision::Allow,
        Ok(Some(push)) => {
            let git = Git {
                dir: push_dir(request.workdir, &push),
            };
            prepare(&git, &push).unwrap_or_else(|early| early)
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(name: &str, ahead: usize, non_default: bool) -> Candidate {
        Candidate {
            ahead,
            non_default,
            name: name.to_owned(),
        }
    }

    #[test]
    fn nearest_base_wins() {
        let picked = pick_base([
            candidate("origin/main", 5, false),
            candidate("origin/dev", 2, true),
        ]);
        assert_eq!(picked.as_deref(), Some("origin/dev"));
    }

    #[test]
    fn default_branch_wins_a_tie() {
        let picked = pick_base([
            candidate("origin/dev", 2, true),
            candidate("origin/main", 2, false),
        ]);
        assert_eq!(picked.as_deref(), Some("origin/main"));
    }

    #[test]
    fn no_candidates_means_no_base() {
        assert_eq!(pick_base([]), None);
    }

    #[test]
    fn own_and_symbolic_refs_are_not_candidates() {
        assert!(!is_candidate_name("origin", "origin/feat"));
        assert!(!is_candidate_name("origin/HEAD", "origin/feat"));
        assert!(!is_candidate_name("origin/feat", "origin/feat"));
        assert!(is_candidate_name("origin/main", "origin/feat"));
    }

    #[test]
    fn shared_and_default_branches_are_never_rebased() {
        assert!(is_shared_branch("main", None));
        assert!(is_shared_branch("release", Some("release")));
        assert!(!is_shared_branch("feat/x", Some("main")));
    }

    #[test]
    fn lease_is_pinned_to_the_seen_remote_tip() {
        assert_eq!(
            lease_flag("feat/x", Some("abc123")).as_deref(),
            Some("--force-with-lease=feat/x:abc123")
        );
        assert_eq!(lease_flag("feat/x", None), None);
    }

    #[test]
    fn notice_mentions_force_only_when_leased() {
        assert!(notice("origin/main", true).contains("--force-with-lease"));
        assert!(!notice("origin/main", false).contains("--force-with-lease"));
    }

    #[test]
    fn other_profiles_and_tools_are_ignored() {
        let terminal = json!({"tool_name":"terminal","tool_input":{"command":"git push"}});
        assert!(parse_request(&terminal).is_some());
        let other =
            json!({"profile":"x","tool_name":"terminal","tool_input":{"command":"git push"}});
        assert!(parse_request(&other).is_none());
        let browser = json!({"tool_name":"browser","tool_input":{"command":"git push"}});
        assert!(parse_request(&browser).is_none());
    }

    #[test]
    fn workdir_falls_back_to_cwd_then_dot() {
        let with_cwd = json!({"tool_name":"terminal","cwd":"/w","tool_input":{"command":"x"}});
        assert_eq!(parse_request(&with_cwd).unwrap().workdir, "/w");
        let bare = json!({"tool_name":"terminal","tool_input":{"command":"x"}});
        assert_eq!(parse_request(&bare).unwrap().workdir, ".");
    }
}
