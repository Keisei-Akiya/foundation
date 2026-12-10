use crate::domains::guardrail::clients::Git;
use crate::domains::guardrail::core::push::{
    find_push, is_candidate_name, is_plain_push, is_shared_branch, lease_flag, notice, pick_base,
    push_dir, rewrite, Candidate, Decision, Push, CHAINED_PUSH, REMOTE,
};
use crate::domains::guardrail::core::worktrunk::command_segments;
use crate::shared::schemes::{block, HookPayload, ModifyArgs, ModifyReply, Profile};
use crate::shared::stdout::emit;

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
fn parse_request(payload: &HookPayload) -> Option<Request<'_>> {
    let other_profile = match &payload.profile {
        Some(Profile::Name(name)) => name != "default",
        Some(Profile::Other(_)) => true,
        None => false,
    };
    if other_profile || payload.tool_name.as_deref() != Some("terminal") {
        return None;
    }
    let input = payload.input()?;
    let command = input.command.as_deref()?;
    let workdir = input
        .workdir
        .as_deref()
        .or(payload.cwd.as_deref())
        .unwrap_or(".");
    Some(Request { command, workdir })
}

fn decide(payload: &HookPayload) -> Decision {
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
pub fn run(payload: &HookPayload) {
    match decide(payload) {
        Decision::Allow => println!("{{}}"),
        Decision::Block(message) => emit(&block(message)),
        Decision::Modify(command) => emit(&ModifyReply {
            action: "modify",
            args: ModifyArgs { command },
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn other_profiles_and_tools_are_ignored() {
        let terminal = json!({"tool_name":"terminal","tool_input":{"command":"git push"}});
        assert!(parse_request(&HookPayload::parse(&terminal)).is_some());
        let other =
            json!({"profile":"x","tool_name":"terminal","tool_input":{"command":"git push"}});
        assert!(parse_request(&HookPayload::parse(&other)).is_none());
        let browser = json!({"tool_name":"browser","tool_input":{"command":"git push"}});
        assert!(parse_request(&HookPayload::parse(&browser)).is_none());
    }

    #[test]
    fn workdir_falls_back_to_cwd_then_dot() {
        let with_cwd = json!({"tool_name":"terminal","cwd":"/w","tool_input":{"command":"x"}});
        assert_eq!(
            parse_request(&HookPayload::parse(&with_cwd))
                .unwrap()
                .workdir,
            "/w"
        );
        let bare = json!({"tool_name":"terminal","tool_input":{"command":"x"}});
        assert_eq!(
            parse_request(&HookPayload::parse(&bare)).unwrap().workdir,
            "."
        );
    }
}
