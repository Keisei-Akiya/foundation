---
name: git-worktrunk-policy
description: Use when creating Git branches or worktrees in Hermes.
---

For a new branch or worktree, use `wt switch --create <branch> --no-cd`. Do not invent a branch-naming or base-branch rule; follow Worktrunk's defaults unless the user specifies a base. When basing work on remote state, run `git fetch origin` and pass `--base origin/main`.

After creating a worktree, run `git worktree list` and use the actual path it reports. Do not delete branches or worktrees without explicit permission. Do not approve project hooks on the user's behalf; stop and ask the user when an approval is required.

The default Hermes terminal guard blocks many direct Git branch/worktree creation forms. It is best-effort and does not cover every shell indirection, alternate tool, or Git syntax. It does not grant permission to delete branches or worktrees.

Before a plain `git push` (default profile, terminal tool), the `push-rebase` hook runs `git fetch origin`, finds the base branch the current branch was cut from (the `origin/*` branch with the fewest commits ahead, `origin/main` on a tie), and rebases onto it. If the rebase rewrites a branch that already exists on origin, the hook adds `--force-with-lease=<branch>:<sha>` to the push. It never touches `main`, `master`, `develop`, `trunk` or the remote default branch, and leaves pushes that name another remote, a refspec, `--force`, `--delete`, `--tags` and similar flags alone. A rebase conflict is aborted and the push is blocked. A dirty working tree blocks the push. Run `git push` as its own command; chaining it with `&&`, `;` or a pipe is blocked.
