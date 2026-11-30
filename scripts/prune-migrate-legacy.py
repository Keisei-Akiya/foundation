import os
import re
import subprocess
import sys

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
        if (
            not os.path.isdir(candidate)
            or subprocess.run(
                ["git", "-C", candidate, "rev-parse", "--show-toplevel"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            ).returncode
            != 0
        ):
            continue
        if candidate not in targets:
            targets.append(candidate)
if ambiguous or not targets:
    if not targets and not ambiguous:
        print(
            f"install.sh: warning: no valid Git repository target found in {source}; preserving legacy cron",
            file=sys.stderr,
        )
    raise SystemExit(1)
with open(destination, "w", encoding="utf-8") as config:
    config.write("".join(target + "\n" for target in targets))
os.chmod(destination, 0o600)
print(f"Migrated {len(targets)} legacy prune target(s) to {destination}")
