#!/bin/sh
set -eu

share_dir=${1:?usage: install-prune.sh SHARE_DIR}
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT INT TERM

# Keep user-maintained targets outside the replaceable release tree.
prune_config="$HOME/.config/foundation/prune-repositories"
mkdir -p "$(dirname "$prune_config")"
legacy_migration_ok=1
legacy_script="$HOME/bin/foundation-prune"
if [ ! -f "$prune_config" ] && [ -f "$legacy_script" ]; then
  if python3 -I "$share_dir/scripts/prune-migrate-legacy.py" "$legacy_script" "$prune_config"; then
    :
  else
    legacy_migration_ok=0
  fi
elif [ ! -f "$prune_config" ]; then
  : > "$prune_config"
  chmod 0600 "$prune_config"
fi
chmod +x "$share_dir/scripts/foundation-prune.sh"
if ! command -v crontab >/dev/null 2>&1; then
  printf 'install.sh: warning: crontab unavailable; scheduled pruning was not registered\n' >&2
else
  cron_tmp="$tmp/crontab"
  if crontab -l > "$cron_tmp" 2>"$tmp/crontab.stderr"; then
    cron_available=1
  elif grep -qi 'no crontab' "$tmp/crontab.stderr"; then
    : > "$cron_tmp"
    cron_available=1
  else
    printf 'install.sh: warning: could not read crontab; scheduled pruning was not registered\n' >&2
    cron_available=0
  fi
  if [ "$cron_available" -eq 1 ] && [ "$legacy_migration_ok" -eq 1 ]; then
    cron_dir="${XDG_STATE_HOME:-$HOME/.local/state}/foundation"
    mkdir -p "$cron_dir"
    if [ -s "$cron_tmp" ]; then
      backup="$cron_dir/crontab.$(date +%Y%m%d%H%M%S).bak"
      suffix=0
      while [ -e "$backup" ]; do
        suffix=$((suffix + 1))
        backup="$cron_dir/crontab.$(date +%Y%m%d%H%M%S).$suffix.bak"
      done
      cp -p "$cron_tmp" "$backup"
      chmod 0600 "$backup"
    fi
    python3 -I "$share_dir/scripts/prune-update-crontab.py" \
      "$cron_tmp" "$tmp/crontab.new" "$share_dir/scripts/foundation-prune.sh" "$HOME" "$legacy_migration_ok"
    if ! crontab "$tmp/crontab.new" 2>"$tmp/crontab-install.stderr"; then
      printf 'install.sh: warning: could not update crontab; scheduled pruning was not registered\n' >&2
    fi
  fi
fi
