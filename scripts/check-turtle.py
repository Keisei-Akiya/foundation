import argparse
import shutil
import subprocess
import tempfile
from pathlib import Path


def staged_paths():
    output = subprocess.check_output([
        "git", "diff", "--cached", "--name-only", "--diff-filter=ACMR",
        "-z", "--", ":(glob)ontologies/**/*.ttl",
    ])
    return tuple(Path(name) for name in output.decode().split("\0") if name)


def check(path):
    subprocess.run(["open-ontologies", "validate", "--no-connect", str(path)], check=True)
    subprocess.run(["turtlefmt", "--check", str(path)], check=True)


def check_staged(path):
    with tempfile.TemporaryDirectory() as directory:
        snapshot = Path(directory) / path.name
        snapshot.write_bytes(subprocess.check_output(["git", "show", f":{path}"]))
        check(snapshot)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--staged", action="store_true")
    staged = parser.parse_args().staged
    paths = staged_paths() if staged else sorted(Path("ontologies").rglob("*.ttl"))
    if not paths:
        return
    for tool in ("open-ontologies", "turtlefmt"):
        if not shutil.which(tool):
            parser.exit(1, f"{tool} is required; see ontologies/README.md\n")
    for path in paths:
        print(f"Checking {path}", flush=True)
        if staged:
            check_staged(path)
        else:
            check(path)


if __name__ == "__main__":
    main()
