#!/usr/bin/env python3
"""Build diagram selection specs and validate foundation decide results."""

import json
import sys
from pathlib import Path


CONFIG_PATH = Path(__file__).with_name("questions.json")
USAGE = (
    "usage: spec.py category <request-file>\n"
    "       spec.py type <category> <request-file>\n"
    "       spec.py resolve <category|type> <result.json>"
)


def load_config():
    with CONFIG_PATH.open(encoding="utf-8") as stream:
        return json.load(stream)


def read_request(path):
    return Path(path).read_text(encoding="utf-8")


def make_spec(kind, config, request, category=None):
    if kind == "category":
        question = config["category"]
    else:
        assert category is not None
        question = config["type"][category]
    value = {"request": request}
    if category is not None:
        value["category"] = category
    return {"input": value, "questions": [question]}


def none():
    print("none")
    return 0


def answer_for(result, question_name):
    answers = result.get("answers")
    if isinstance(answers, dict):
        answer = answers.get(question_name)
    elif isinstance(answers, list):
        matches = [
            item for item in answers
            if isinstance(item, dict) and item.get("name") == question_name
        ]
        if len(matches) != 1:
            return None
        answer = matches[0]
    else:
        return None
    if not isinstance(answer, dict) or answer.get("type") != "choice":
        return None
    choice = answer.get("choice")
    return choice if isinstance(choice, str) else None


def resolve(kind, path, config):
    try:
        result = json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError):
        return none()
    if not isinstance(result, dict) or "error" in result:
        return none()
    question = config[kind] if kind == "category" else None
    if kind == "type":
        allowed = {
            value
            for definition in config["type"].values()
            for value in (choice["value"] for choice in definition["choices"])
        }
        question_name = "diagram_type"
    else:
        allowed = {choice["value"] for choice in question["choices"]}
        question_name = question["name"]
    value = answer_for(result, question_name)
    if value not in allowed or value == "none":
        return none()
    print(value)
    return 0


def main(argv):
    try:
        config = load_config()
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        print(f"spec.py: cannot read questions.json: {error}", file=sys.stderr)
        return 1

    if len(argv) == 2 and argv[0] == "category":
        try:
            request = read_request(argv[1])
        except (OSError, UnicodeError) as error:
            print(f"spec.py: cannot read request file: {error}", file=sys.stderr)
            return 1
        print(json.dumps(make_spec("category", config, request), ensure_ascii=False))
        return 0

    if len(argv) == 3 and argv[0] == "type":
        category = argv[1]
        if category not in {choice["value"] for choice in config["category"]["choices"]}:
            print(USAGE, file=sys.stderr)
            return 2
        if category not in config["type"]:
            return none()
        try:
            request = read_request(argv[2])
        except (OSError, UnicodeError) as error:
            print(f"spec.py: cannot read request file: {error}", file=sys.stderr)
            return 1
        print(json.dumps(make_spec("type", config, request, category), ensure_ascii=False))
        return 0

    if len(argv) == 3 and argv[0] == "resolve" and argv[1] in {"category", "type"}:
        return resolve(argv[1], argv[2], config)

    print(USAGE, file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
