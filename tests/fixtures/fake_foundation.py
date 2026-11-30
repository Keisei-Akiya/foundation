#!/usr/bin/env python3
import json
import os
import sys
from typing import Any, cast

payload = json.loads(sys.stdin.read())
capture_path = os.environ["FAKE_CAPTURE"]
provider = (
    sys.argv[sys.argv.index("--provider") + 1]
    if "--provider" in sys.argv
    else None
)
format_kind = {
    "typesafe": "dict",
    "microsoft": "dict",
    "openai": "list",
    "openai-codex": "list",
}.get(provider or "", os.environ.get("FAKE_FORMAT", "dict"))
payload["_argv"] = sys.argv[1:]

with open(capture_path, "a", encoding="utf-8") as capture_file:
    capture_file.write(json.dumps(payload, ensure_ascii=False) + "\n")

answers: dict[str, Any] | list[dict[str, Any]] = {} if format_kind == "dict" else []
for question in payload["questions"]:
    name = question["name"]
    kind = question["type"]
    if os.environ.get("FAKE_PARTIAL") and name.endswith("_location"):
        continue

    if kind == "predicate":
        probability = 1.0 if os.environ.get("FAKE_LOW") else 0.0
        answer = (
            {"type": "noul", "noul": probability}
            if format_kind == "dict"
            else {"name": name, "type": "predicate", "probability": probability}
        )
    else:
        ids = [choice["value"] for choice in question["choices"]]
        selected = ids[0]
        if format_kind == "dict":
            answer = {
                "type": "choice",
                "choice": selected,
                "confidence": 1.0,
                "probabilities": {
                    value: 1.0 if value == selected else 0.0 for value in ids
                },
            }
        else:
            answer = {
                "name": name,
                "type": "choice",
                "choice": selected,
                "probabilities": [
                    {
                        "value": value,
                        "probability": 1.0 if value == selected else 0.0,
                    }
                    for value in ids
                ],
            }

    if isinstance(answers, dict):
        answers[name] = answer
    else:
        answers.append(answer)

mode = os.environ.get("FAKE_MODE", "")
if mode == "duplicate_answer" and isinstance(answers, list):
    answers.append(answers[0].copy())
if mode == "duplicate_probability" and isinstance(answers, list):
    answer = next(
        item for item in cast(list[dict[str, Any]], answers) if item["type"] == "choice"
    )
    answer["probabilities"].append(answer["probabilities"][0].copy())
if mode == "invalid_probability":
    answer = next(
        item for item in cast(list[dict[str, Any]], answers) if item["type"] == "predicate"
    )
    answer["probability"] = 1.2
if mode == "unknown_metadata":
    cast(list[dict[str, Any]], answers).append(
        {"name": "metadata", "type": "metadata", "value": "ignored"}
    )

response = {"answers": answers, "metadata": {"ignored": True}}
print("not json" if mode == "malformed_json" else json.dumps(response, ensure_ascii=False))
sys.exit(int(os.environ.get("FAKE_EXIT", "0")))
