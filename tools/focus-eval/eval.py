#!/usr/bin/env python3
"""focus の合成ラベル評価を行う。利用者の実会話は受け付けない。"""

import argparse
import hashlib
import json
import os
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATASET = HERE / "synthetic.jsonl"
FOCI = {"inspect", "implement", "verify", "answer"}


class EvalError(Exception):
    pass


def load_dataset(path):
    records = []
    seen = set()
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        where = f"{path}:{number}"
        try:
            rec = json.loads(line)
        except json.JSONDecodeError as exc:
            raise EvalError(f"{where}: invalid JSON") from exc
        if not isinstance(rec, dict) or not all(key in rec for key in ("id", "source", "previous_ai_message", "user_message", "labels")):
            raise EvalError(f"{where}: required fields are missing")
        if rec["source"] != "synthetic":
            raise EvalError(f"{where}: only synthetic records are allowed")
        if not isinstance(rec["id"], str) or not rec["id"] or rec["id"] in seen:
            raise EvalError(f"{where}: id must be unique and non-empty")
        if not isinstance(rec["user_message"], str) or not rec["user_message"].strip():
            raise EvalError(f"{where}: user_message must be non-empty")
        if rec["previous_ai_message"] is not None and not isinstance(rec["previous_ai_message"], str):
            raise EvalError(f"{where}: previous_ai_message must be string or null")
        if not isinstance(rec["labels"], dict) or rec["labels"].get("focus") not in FOCI | {"human"}:
            raise EvalError(f"{where}: labels.focus must be a focus or human")
        seen.add(rec["id"])
        records.append(rec)
    if not records:
        raise EvalError(f"{path}: no records")
    return records


def command(binary, args, payload, timeout=90):
    try:
        proc = subprocess.run([binary, *args], input=json.dumps(payload, ensure_ascii=False), capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        raise EvalError("timeout") from None
    if proc.returncode != 0:
        raise EvalError(f"exit_{proc.returncode}")
    try:
        return json.loads(proc.stdout)
    except json.JSONDecodeError:
        raise EvalError("invalid_json") from None


def focus_input(record):
    return {"previous_ai_message": record["previous_ai_message"], "user_message": record["user_message"]}


def dry_run(records, binary):
    endpoints, models = set(), set()
    for record in records:
        spec = command(binary, ["focus", "--dry-run"], focus_input(record))
        if spec.get("input") != focus_input(record):
            raise EvalError(f"{record['id']}: focus dry-run input mismatch")
        questions = spec.get("questions")
        if not isinstance(questions, list) or {q.get("name") for q in questions} != FOCI:
            raise EvalError(f"{record['id']}: focus question set mismatch")
        request = command(binary, ["decide", "--dry-run"], spec)
        url = request.get("url")
        model = request.get("body", {}).get("model")
        if not isinstance(url, str) or not isinstance(model, str):
            raise EvalError(f"{record['id']}: decide dry-run omitted target or model")
        sent = request.get("body", {}).get("input", [{}])[0].get("content", [{}])[0].get("data")
        if sent != focus_input(record):
            raise EvalError(f"{record['id']}: decide dry-run input mismatch")
        endpoints.add(url)
        models.add(model)
        print(json.dumps({"id": record["id"], "url": url, "body": request["body"]}, ensure_ascii=False))
    provider = os.environ.get("FOUNDATION_DECIDE_PROVIDER") or "openai-codex (default)"
    print(f"dry-run verified: {len(records)} synthetic records")
    print(f"configured provider: {provider}")
    print(f"model(s): {', '.join(sorted(models))}")
    print(f"target(s): {', '.join(sorted(endpoints))}")
    print("request content: input and four focus questions only; no real conversation data")
    return {"provider": provider, "models": sorted(models), "targets": sorted(endpoints)}


def run_one(record, binary):
    expected = record["labels"]["focus"]
    try:
        result = command(binary, ["focus"], focus_input(record))
    except EvalError as exc:
        return {"id": record["id"], "expected": expected, "outcome": "error", "error": str(exc)}
    route = result.get("route")
    probabilities = result.get("probabilities")
    if isinstance(probabilities, dict) and set(probabilities) == FOCI and all(
        isinstance(probability, (int, float)) and not isinstance(probability, bool)
        and 0 <= probability <= 1
        for probability in probabilities.values()
    ):
        probabilities = {focus: probabilities[focus] for focus in sorted(FOCI)}
    else:
        probabilities = None
    common = {"probabilities": probabilities, "route": route, "reason": result.get("reason")}
    if route == "hint" and result.get("focus") in FOCI:
        if probabilities is None:
            return {"id": record["id"], "expected": expected, **common,
                    "outcome": "error", "error": "missing_or_invalid_probabilities"}
        actual = result["focus"]
        return {"id": record["id"], "expected": expected, "actual": actual, **common,
                "outcome": "correct" if actual == expected else "wrong_selection"}
    if route == "human" and result.get("reason") == "low_confidence":
        if probabilities is None:
            return {"id": record["id"], "expected": expected, **common,
                    "outcome": "error", "error": "missing_or_invalid_probabilities"}
        outcome = "abstain" if expected == "human" else "unexpected_abstain"
        return {"id": record["id"], "expected": expected, "actual": "human", **common, "outcome": outcome}
    if route == "human" and result.get("reason") == "undecidable":
        return {"id": record["id"], "expected": expected, "actual": "human", **common,
                "outcome": "error", "error": "undecidable (provider/response failure not distinguishable by focus CLI)"}
    return {"id": record["id"], "expected": expected, **common, "outcome": "error", "error": "invalid_result"}


def score(rows):
    keys = ("correct", "wrong_selection", "abstain", "unexpected_abstain", "error")
    return {key: sum(row["outcome"] == key for row in rows) for key in keys}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true", help="送信先と送信本文を全件確認する")
    parser.add_argument("--run", action="store_true", help="合成データを現在の foundation decide 設定で実行する")
    parser.add_argument("--binary", default="./target/debug/foundation")
    parser.add_argument("--results", type=Path, default=HERE / "results.json")
    args = parser.parse_args()
    try:
        records = load_dataset(DATASET)
        if args.dry_run:
            dry_run(records, args.binary)
        elif args.run:
            if args.results.exists():
                raise EvalError(f"refusing to overwrite existing results: {args.results}")
            preflight = dry_run(records, args.binary)
            rows = []
            for record in records:
                row = run_one(record, args.binary)
                rows.append(row)
                if row["outcome"] == "error":
                    break
            revision = subprocess.run(["git", "rev-parse", "HEAD"], cwd=HERE.parent.parent,
                                      check=True, capture_output=True, text=True).stdout.strip()
            report = {
                "timestamp_utc": datetime.now(timezone.utc).isoformat(),
                "provider": preflight["provider"],
                "models": preflight["models"],
                "targets": preflight["targets"],
                "revision": revision,
                "dataset": DATASET.name,
                "dataset_sha256": hashlib.sha256(DATASET.read_bytes()).hexdigest(),
                "n": len(rows), "complete": len(rows) == len(records) and not score(rows)["error"],
                "counts": score(rows), "rows": rows,
            }
            with args.results.open("x", encoding="utf-8") as output:
                output.write(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
            print(f"records: {len(rows)}")
            for key, count in report["counts"].items():
                print(f"{key}: {count}")
            print(f"results: {args.results}")
            if report["counts"]["error"]:
                failed = rows[-1]
                print(f"stopped at {failed['id']}: {failed.get('error', 'evaluation error')}", file=sys.stderr)
                return 1
        else:
            print(f"valid synthetic records: {len(records)}")
            counts = {label: sum(r["labels"]["focus"] == label for r in records) for label in sorted(FOCI | {"human"})}
            print("labels:", json.dumps(counts, ensure_ascii=False))
            print("specify --dry-run before --run")
    except (EvalError, OSError) as exc:
        print(f"focus-eval: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
