#!/bin/sh
# foundation installer.
#
#   curl -fsSL https://raw.githubusercontent.com/Keisei-Akiya/foundation/main/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/Keisei-Akiya/foundation/main/install.sh | sh -s -- --version X.Y.Z
#
# Replace X.Y.Z with the actual version of a published release.
# Downloads the prebuilt release from GitHub Releases, verifies its SHA256, then
# installs into <HERMES_HOME>. Hermes CLI enables the native plugin and registers
# the installed skills directory; hook allowlists are untouched and Hermes is
# never restarted. The native plugin is always enabled.
set -eu

REPO="Keisei-Akiya/foundation"
TARGET="x86_64-unknown-linux-musl"
ASSET="foundation-$TARGET.tar.gz"

version="latest"
hermes_home="${HERMES_HOME:-${HOME:?HOME is not set}/.hermes}"

usage() {
  cat <<EOF
Usage: install.sh [--version X.Y.Z] [--hermes-home DIR]

Installs foundation (foundation binary, adapters, skills, docs).

  --version X.Y.Z    Release to install (default: latest).
  --hermes-home DIR  Target Hermes home (default: \$HERMES_HOME or ~/.hermes).

Installed paths:
  <HERMES_HOME>/bin/foundation
  <HERMES_HOME>/foundation/   (adapters, skills, docs, VERSION)

Environment:
  FOUNDATION_BASE_URL  Override the download base URL (testing; file:// allowed).
EOF
}

die() { printf 'install.sh: %s\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --version)
      [ $# -ge 2 ] || die "missing value for --version"
      version="${2#v}"; shift ;;
    --hermes-home)
      [ $# -ge 2 ] || die "missing value for --hermes-home"
      hermes_home="$2"; shift ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; die "unknown argument: $1" ;;
  esac
  shift
done

case "$version" in
  latest) ;;
  *[!0-9A-Za-z.+-]*|"") die "invalid version: $version" ;;
esac

[ "$(uname -s)" = "Linux" ] || die "unsupported OS: $(uname -s) (Linux x86_64 only)"
case "$(uname -m)" in
  x86_64|amd64) ;;
  *) die "unsupported architecture: $(uname -m) (Linux x86_64 only)" ;;
esac

for cmd in curl tar sha256sum install mktemp python3; do
  command -v "$cmd" >/dev/null 2>&1 || die "required command not found: $cmd"
done

if [ -n "${FOUNDATION_BASE_URL:-}" ]; then
  base_url="$FOUNDATION_BASE_URL"
elif [ "$version" = "latest" ]; then
  base_url="https://github.com/$REPO/releases/latest/download"
else
  base_url="https://github.com/$REPO/releases/download/v$version"
fi

tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT INT TERM

printf 'Downloading %s (%s)\n' "$ASSET" "$version"
curl -fsSL --proto '=https,file' --tlsv1.2 -o "$tmp/$ASSET" "$base_url/$ASSET" \
  || die "download failed: $base_url/$ASSET"
curl -fsSL --proto '=https,file' --tlsv1.2 -o "$tmp/$ASSET.sha256" "$base_url/$ASSET.sha256" \
  || die "download failed: $base_url/$ASSET.sha256"

# The checksum file names the asset; verify from inside the download directory.
(cd "$tmp" && sha256sum -c "$ASSET.sha256" >/dev/null 2>&1) \
  || die "SHA256 verification failed for $ASSET"
printf 'SHA256 verified.\n'

mkdir -p "$tmp/x"
tar -xzf "$tmp/$ASSET" -C "$tmp/x"
src="$tmp/x/foundation"
[ -x "$src/bin/foundation" ] || die "archive is missing bin/foundation"
[ -f "$src/VERSION" ] || die "archive is missing VERSION"
[ -f "$src/adapters/hermes/widgets/foundation-diagram.mjs" ] \
  || die "archive is missing adapters/hermes/widgets/foundation-diagram.mjs"
installed_version="$(cat "$src/VERSION")"

mkdir -p "$hermes_home"
hermes_home="$(cd "$hermes_home" && pwd -P)"
bin_dir="$hermes_home/bin"
share_dir="$hermes_home/foundation"
widget_dir="$hermes_home/tui-widgets"
widget_path="$widget_dir/foundation-diagram.mjs"
if [ -e "$widget_path" ] || [ -L "$widget_path" ]; then
  [ -f "$widget_path" ] && [ ! -L "$widget_path" ] \
    || die "$widget_path exists and is not a foundation widget; refusing to replace it"
  widget_marker=""
  IFS= read -r widget_marker < "$widget_path" || true
  [ "$widget_marker" = "// Managed by foundation. Do not edit this copy." ] \
    || die "$widget_path exists and is not a foundation widget; refusing to replace it"
fi
mkdir -p "$bin_dir"

install -m 0755 "$src/bin/foundation" "$bin_dir/foundation.new"
mv -f "$bin_dir/foundation.new" "$bin_dir/foundation"
rm -rf "$src/bin"

# Replace the shared tree in two renames so a failure leaves the old copy intact.
rm -rf "$share_dir.new"
mv "$src" "$share_dir.new"
rm -rf "$share_dir.old"
[ ! -e "$share_dir" ] || mv "$share_dir" "$share_dir.old"
mv "$share_dir.new" "$share_dir"
rm -rf "$share_dir.old"

# Keep the foundation widget in its own namespaced filename. Refuse to replace
# a user file at that path unless it carries the managed marker above.
mkdir -p "$widget_dir"
install -m 0644 "$share_dir/adapters/hermes/widgets/foundation-diagram.mjs" "$widget_path.new"
mv -f "$widget_path.new" "$widget_path"

# Place the native plugin where Hermes discovers it. A foreign
# plugins/foundation is left untouched; Hermes CLI activation follows below.
plugin_link="$hermes_home/plugins/foundation"
plugin_target="../foundation/adapters/hermes/plugin"
plugin_note="plugin : $plugin_link"
plugin_conflict=0
if [ -L "$plugin_link" ] || [ ! -e "$plugin_link" ]; then
  mkdir -p "$hermes_home/plugins"
  ln -sfn "$plugin_target" "$plugin_link"
else
  plugin_note="plugin : skipped ($plugin_link already exists and is not a symlink)"
  plugin_conflict=1
fi

cat <<EOF

Installed foundation $installed_version
  binary: $bin_dir/foundation
  files : $share_dir
  $plugin_note

EOF

[ "$plugin_conflict" -eq 0 ] || die "installation completed but $plugin_link already exists and is not a symlink; refusing to enable the native plugin"
command -v hermes >/dev/null 2>&1 || die "hermes CLI not found; installation completed but plugin could not be enabled"
skills_dir="$share_dir/skills"
if ! external_dirs="$(HERMES_HOME="$hermes_home" hermes config get skills.external_dirs --json 2>"$tmp/config-get.stderr")"; then
  [ ! -s "$tmp/config-get.stderr" ] || {
    printf 'install.sh: Hermes config get skills.external_dirs failed:\n' >&2
    cat "$tmp/config-get.stderr" >&2
  }
  die "installation completed but Hermes skills configuration could not be read"
fi
merged_external_dirs="$(printf '%s' "$external_dirs" | python3 -I -c 'import json, sys
try:
    entries = json.load(sys.stdin)
except json.JSONDecodeError as error:
    print(f"invalid JSON at line {error.lineno}, column {error.colno}", file=sys.stderr)
    raise SystemExit(1)
if not isinstance(entries, list) or not all(isinstance(entry, str) for entry in entries):
    print("expected skills.external_dirs to be a JSON list of strings", file=sys.stderr)
    raise SystemExit(1)
skills_dir = sys.argv[1]
if skills_dir not in entries:
    entries.append(skills_dir)
print(json.dumps(entries, ensure_ascii=False))' "$skills_dir")" || die "installation completed but Hermes skills configuration is invalid; see the parsing diagnostic above"
if ! HERMES_HOME="$hermes_home" hermes config set skills.external_dirs "$merged_external_dirs" >/dev/null 2>"$tmp/config-set.stderr"; then
  [ ! -s "$tmp/config-set.stderr" ] || {
    printf 'install.sh: Hermes config set skills.external_dirs failed:\n' >&2
    cat "$tmp/config-set.stderr" >&2
  }
  die "installation completed but the foundation skills directory could not be registered with Hermes"
fi
HERMES_HOME="$hermes_home" hermes plugins enable foundation \
  || die "enabling the native plugin failed (the install itself is complete)"

# Keep user-maintained targets outside the replaceable release tree.
prune_config="$HOME/.config/foundation/prune-repositories"
mkdir -p "$(dirname "$prune_config")"
legacy_migration_ok=1
legacy_script="$HOME/bin/foundation-prune"
if [ ! -f "$prune_config" ] && [ -f "$legacy_script" ]; then
  if python3 -I - "$legacy_script" "$prune_config" <<'PY'
import os, re, subprocess, sys
source, destination = sys.argv[1:]
targets = []
ambiguous = False
with open(source, encoding="utf-8") as legacy:
    for number, raw in enumerate(legacy, 1):
        line = raw.rstrip("\n")
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if not re.match(r"^\s*cd(?:\s|$)", line):
            continue
        if line.strip() in ("cd /", "cd -- /"):
            continue
        match = re.fullmatch(r"\s*cd(?: --)? (?:'(/[^'\n]*)'|\"(/[^\"\n]*)\"|(/[^\s;&|<>`$()\\]+))\s*", line)
        if not match:
            ambiguous = True
            print(f"install.sh: warning: ambiguous legacy prune command at {source}:{number}; review it and add absolute Git repository paths to {destination}; legacy cron will be preserved", file=sys.stderr)
            continue
        unquoted = match.group(3)
        if unquoted is not None and any(char in unquoted for char in "*?[]"):
            ambiguous = True
            print(f"install.sh: warning: ambiguous legacy prune command at {source}:{number}; review it and add absolute Git repository paths to {destination}; legacy cron will be preserved", file=sys.stderr)
            continue
        quoted_double = match.group(2)
        if quoted_double is not None and any(char in quoted_double for char in "$`\\\\"):
            ambiguous = True
            print(f"install.sh: warning: ambiguous legacy prune command at {source}:{number}; review it and add absolute Git repository paths to {destination}; legacy cron will be preserved", file=sys.stderr)
            continue
        candidate_text = next(part for part in match.groups() if part is not None)
        candidate = os.path.realpath(candidate_text)
        if (not os.path.isdir(candidate)
                or subprocess.run(["git", "-C", candidate, "rev-parse", "--show-toplevel"],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode != 0):
            continue
        if candidate not in targets:
            targets.append(candidate)
if ambiguous or not targets:
    if not targets and not ambiguous:
        print(f"install.sh: warning: no valid Git repository target found in {source}; preserving legacy cron", file=sys.stderr)
    raise SystemExit(1)
with open(destination, "w", encoding="utf-8") as config:
    config.write("".join(target + "\n" for target in targets))
os.chmod(destination, 0o600)
print(f"Migrated {len(targets)} legacy prune target(s) to {destination}")
PY
  then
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
      while [ -e "$backup" ]; do suffix=$((suffix + 1)); backup="$cron_dir/crontab.$(date +%Y%m%d%H%M%S).$suffix.bak"; done
      cp -p "$cron_tmp" "$backup"
      chmod 0600 "$backup"
    fi
    python3 -I - "$cron_tmp" "$tmp/crontab.new" "$share_dir/scripts/foundation-prune.sh" "$HOME" "$legacy_migration_ok" <<'PY'
import shlex, sys
source, destination, script, home, migration_ok = sys.argv[1:]
if any(value in script for value in ("\n", "\r", "%")):
    print("install.sh: unsupported newline or % in prune script path", file=sys.stderr)
    raise SystemExit(1)
def legacy_prune(line):
    try:
        fields = shlex.split(line, comments=False, posix=True)
    except ValueError:
        return False, False
    if len(fields) not in (6, 9) or fields[:5] != ["30", "4", "*", "*", "*"]:
        return False, False
    executable = fields[5]
    valid_names = {"~/bin/foundation-prune", home + "/bin/foundation-prune"}
    if executable not in valid_names:
        return False, False
    has_log = len(fields) == 9
    if has_log:
        log_paths = {home + "/infra/logs/foundation-prune.log", "~/infra/logs/foundation-prune.log"}
        if fields[6] != ">>" or fields[7] not in log_paths or fields[8] != "2>&1":
            return False, False
    return True, has_log
lines = open(source, encoding="utf-8").read().splitlines()
kept = []
i = 0
legacy_log = False
while i < len(lines):
    line = lines[i]
    if line == "# foundation-prune" and i + 1 < len(lines):
        following = lines[i + 1]
        is_following_legacy, following_has_log = legacy_prune(following)
        if is_following_legacy and migration_ok == "1":
            legacy_log = legacy_log or following_has_log
            i += 2
            continue
        try:
            fields = shlex.split(following)
        except ValueError:
            fields = []
        managed_log = (
            len(fields) == 9
            and fields[6:] == [">>", home + "/infra/logs/foundation-prune.log", "2>&1"]
        )
        if (
            len(fields) in (6, 9)
            and fields[:5] == ["30", "4", "*", "*", "*"]
            and fields[5].endswith("/scripts/foundation-prune.sh")
            and (len(fields) == 6 or managed_log)
        ):
            legacy_log = legacy_log or managed_log
            i += 2
            continue
    is_legacy, has_log = legacy_prune(line)
    if is_legacy and migration_ok == "1":
        legacy_log = legacy_log or has_log
        i += 1
        continue
    kept.append(line)
    i += 1
cron_command = "30 4 * * * " + shlex.quote(script)
if legacy_log:
    cron_command += " >> " + shlex.quote(home + "/infra/logs/foundation-prune.log") + " 2>&1"
with open(destination, "w", encoding="utf-8") as output:
    output.write("\n".join(kept + ["# foundation-prune", cron_command]) + "\n")
PY
    if ! crontab "$tmp/crontab.new" 2>"$tmp/crontab-install.stderr"; then
      printf 'install.sh: warning: could not update crontab; scheduled pruning was not registered\n' >&2
    fi
  fi
fi

cat <<EOF
The native plugin is enabled and the foundation skills directory is registered with Hermes. The hook allowlist and running gateway were not changed. Restart the gateway to apply the plugin and skills changes.
To disable the plugin, run:
  HERMES_HOME=$hermes_home hermes plugins disable foundation
EOF
