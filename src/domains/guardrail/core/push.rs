use std::path::{Path, PathBuf};

use super::worktrunk::{basename, git_subcommand, skip_prefix};

pub const REMOTE: &str = "origin";
pub const CHAINED_PUSH: &str = "git push は他のコマンドと連結せず、単独のコマンドで実行する。push 前に origin の base へ rebase するため。";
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
pub enum Decision {
    Allow,
    Block(String),
    Modify(String),
}

pub struct Push<'a> {
    pub tokens: &'a [String],
    pub position: usize,
    pub rest: &'a [String],
}

/// Finds the only `git push` segment. `Err` means push is chained with other commands.
pub fn find_push(segments: &[Vec<String>]) -> Result<Option<Push<'_>>, ()> {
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
pub fn is_plain_push(rest: &[String]) -> bool {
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

/// A remote ref that HEAD could be rebased onto. Field order is the ranking order.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Candidate {
    pub ahead: usize,
    pub non_default: bool,
    pub name: String,
}

pub fn is_candidate_name(name: &str, own: &str) -> bool {
    name != REMOTE && name != "origin/HEAD" && name != own
}

/// Picks the candidate HEAD diverged from most recently, preferring the default branch on ties.
pub fn pick_base(candidates: impl IntoIterator<Item = Candidate>) -> Option<String> {
    candidates.into_iter().min().map(|candidate| candidate.name)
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

pub fn rewrite(push: &Push, extra: Option<&str>, notice: &str) -> String {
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

pub fn is_shared_branch(branch: &str, default_branch: Option<&str>) -> bool {
    SHARED_BRANCHES.contains(&branch) || default_branch == Some(branch)
}

/// `--force-with-lease` pinned to the remote tip we saw, only when that tip is not in our history.
pub fn lease_flag(branch: &str, diverged_remote_tip: Option<&str>) -> Option<String> {
    diverged_remote_tip.map(|sha| format!("--force-with-lease={branch}:{sha}"))
}

pub fn notice(base: &str, leased: bool) -> String {
    if leased {
        format!("foundation push-rebase: {base} へ rebase した。履歴が変わったため --force-with-lease で push する。")
    } else {
        format!("foundation push-rebase: {base} へ rebase した。")
    }
}

pub fn push_dir(workdir: &str, push: &Push) -> PathBuf {
    match git_dir_option(push) {
        Some(option) => Path::new(workdir).join(option),
        None => PathBuf::from(workdir),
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
}
