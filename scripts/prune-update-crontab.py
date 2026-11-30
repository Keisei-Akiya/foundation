import shlex
import sys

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


with open(source, encoding="utf-8") as input_file:
    lines = input_file.read().splitlines()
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
