#!/bin/sh
set -u

home=${HOME:?HOME is not set}
config=${FOUNDATION_PRUNE_CONFIG:-$home/.config/foundation/prune-repositories}
export PATH="$home/.local/share/mise/shims:$home/.local/bin:$PATH"

[ -f "$config" ] || {
  printf 'foundation-prune: repository list not found: %s\n' "$config" >&2
  exit 0
}

failures=0
while IFS= read -r repository || [ -n "$repository" ]; do
  case "$repository" in
    ''|'#'*) continue ;;
    /*) ;;
    *) printf 'foundation-prune: skipping non-absolute path: %s\n' "$repository" >&2; failures=$((failures + 1)); continue ;;
  esac
  if [ ! -d "$repository" ] || ! git -C "$repository" rev-parse --show-toplevel >/dev/null 2>&1; then
    printf 'foundation-prune: skipping missing or non-git repository: %s\n' "$repository" >&2
    failures=$((failures + 1))
    continue
  fi
  printf 'foundation-prune: pruning %s\n' "$repository"
  if ! (cd "$repository" && git fetch --prune origin && wt step prune --foreground); then
    printf 'foundation-prune: failed for %s\n' "$repository" >&2
    failures=$((failures + 1))
  fi
done < "$config"

[ "$failures" -eq 0 ]
