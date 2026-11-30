#!/usr/bin/env python3
"""Review source-file regions and save every probability with a compact summary."""

import argparse
import json
import math
import os
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any

SKILL_DIR = Path(__file__).resolve().parent
LINES_PER_REGION = 40
UNKNOWN = "unknown"


@dataclass(frozen=True)
class Region:
    path: str
    start: int
    end: int
    text: str

    @property
    def id(self) -> str:
        return f"{self.path}:L{self.start}-L{self.end}"


def probability(value: object) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value) and 0 <= value <= 1


def make_regions(path: Path, text: str) -> list[Region]:
    lines = text.splitlines()
    if not lines:
        return []
    resolved = str(path.resolve())
    return [
        Region(resolved, start + 1, min(start + LINES_PER_REGION, len(lines)), "\n".join(lines[start : start + LINES_PER_REGION]))
        for start in range(0, len(lines), LINES_PER_REGION)
    ]


def make_location_question(
    predicate: dict[str, Any],
    choices: list[dict[str, str]],
    has_unknown: bool,
) -> dict[str, Any]:
    principle = predicate["name"]
    return {
        "name": f"{principle}_location",
        "type": "choice",
        "instructions": (
            f"{predicate['instructions']} 最も当てはまる行を一つ選ぶ。確率が低くても一つ選ぶ。"
            "問題の有無は別の predicate 回答で示す。"
            + ("該当行を特定できない、または該当箇所がない場合は unknown を選ぶ。" if has_unknown else "")
        ),
        "choices": choices,
    }


def make_questions(region: Region, principles: list[dict[str, Any]]) -> tuple[list[dict[str, Any]], dict[str, tuple[str, str]]]:
    lines = region.text.splitlines()
    has_unknown = len(lines) < 2
    choices = [
        {"value": f"{region.path}:L{region.start + offset}", "description": f"{region.path}:L{region.start + offset} — {line!r}"}
        for offset, line in enumerate(lines)
    ] + ([{"value": UNKNOWN, "description": "該当行を特定できない、または該当箇所がない。"}] if has_unknown else [])
    questions = [make_location_question(predicate, choices, has_unknown) for predicate in principles]
    names = {
        name: (principle["name"], kind)
        for principle in principles
        for name, kind in (
            (principle["name"], "predicate"),
            (f"{principle['name']}_location", "location"),
        )
    }
    return questions, names


@dataclass(frozen=True)
class ProviderFormat:
    answers_kind: type
    predicate_type: str
    predicate_value: str


@dataclass(frozen=True)
class NormalizedAnswer:
    answer_type: object
    value: object = None
    choice: object = None
    probabilities: tuple[tuple[object, object], ...] = ()
    malformed_probabilities: tuple[str, ...] = ()
    duplicate_probabilities: tuple[str, ...] = ()


@dataclass(frozen=True)
class NormalizedAnswers:
    answers: tuple[tuple[str, object], ...]
    issues: tuple[str, ...]
    predicate_type: str
    choice_type: str = "choice"


FORMATS = {
    dict: ProviderFormat(dict, "noul", "noul"),
    list: ProviderFormat(list, "predicate", "probability"),
}


def normalize_answer_entry(provider_format: ProviderFormat, question_name: str, raw: object) -> NormalizedAnswer | object:
    if not isinstance(raw, dict):
        return raw
    raw_type = raw.get("type")
    answer_type = "predicate" if raw_type == provider_format.predicate_type else raw_type
    if answer_type == "predicate":
        return NormalizedAnswer(answer_type, value=raw.get(provider_format.predicate_value))
    raw_probabilities = raw.get("probabilities")
    if isinstance(raw_probabilities, dict):
        return NormalizedAnswer(answer_type, choice=raw.get("choice"), probabilities=tuple(raw_probabilities.items()))
    if isinstance(raw_probabilities, list):
        raw_items = tuple(
            (item.get("value"), item.get("probability"))
            for item in raw_probabilities
            if isinstance(item, dict) and isinstance(item.get("value"), str)
        )
        malformed = tuple(
            f"{question_name}: malformed choice probability"
            for item in raw_probabilities
            if not isinstance(item, dict) or not isinstance(item.get("value"), str)
        )
        names = tuple(value for value, _ in raw_items)
        duplicates = tuple(
            f"{question_name}: duplicate probability for {value}"
            for value in dict.fromkeys(names)
            if names.count(value) > 1
        )
        items = tuple(
            (value, score)
            for index, (value, score) in enumerate(raw_items)
            if value not in names[:index]
        )
        return NormalizedAnswer(answer_type, choice=raw.get("choice"), probabilities=items, malformed_probabilities=malformed, duplicate_probabilities=duplicates)
    return NormalizedAnswer(answer_type, choice=raw.get("choice"))


def normalize_provider_object(answers: object, expected_names: frozenset[str]) -> tuple[tuple[tuple[str, object], ...], tuple[str, ...]]:
    if not isinstance(answers, dict):
        return (), ("this provider requires answers to be an object",)
    return tuple((name, value) for name, value in answers.items() if isinstance(name, str) and name in expected_names), ()


def normalize_provider_array(answers: object, expected_names: frozenset[str]) -> tuple[tuple[tuple[str, object], ...], tuple[str, ...]]:
    if not isinstance(answers, list):
        return (), ("this provider requires answers to be an array",)
    malformed = tuple("malformed answer entry" for answer in answers if not isinstance(answer, dict) or not isinstance(answer.get("name"), str))
    items = tuple((answer["name"], answer) for answer in answers if isinstance(answer, dict) and isinstance(answer.get("name"), str) and answer["name"] in expected_names)
    return items, malformed


def normalize_object_provider(provider_format: ProviderFormat, response: object, questions: list[dict[str, Any]]) -> NormalizedAnswers:
    if not isinstance(response, dict) or not isinstance(response.get("answers"), (dict, list)):
        return NormalizedAnswers((), ("answers must be an object or array",), provider_format.predicate_type)
    expected_names = frozenset(question["name"] for question in questions)
    items, initial_issues = normalize_provider_object(response["answers"], expected_names)
    normalized = tuple((name, normalize_answer_entry(provider_format, name, answer)) for name, answer in items)
    return NormalizedAnswers(normalized, initial_issues, provider_format.predicate_type)


def normalize_array_provider(provider_format: ProviderFormat, response: object, questions: list[dict[str, Any]]) -> NormalizedAnswers:
    if not isinstance(response, dict) or not isinstance(response.get("answers"), (dict, list)):
        return NormalizedAnswers((), ("answers must be an object or array",), provider_format.predicate_type)
    expected_names = frozenset(question["name"] for question in questions)
    items, initial_issues = normalize_provider_array(response["answers"], expected_names)
    normalized = tuple((name, normalize_answer_entry(provider_format, name, answer)) for name, answer in items)
    return NormalizedAnswers(normalized, initial_issues, provider_format.predicate_type)


NORMALIZERS = {
    dict: normalize_object_provider,
    list: normalize_array_provider,
}


def normalize_answers(response: object, questions: list[dict[str, Any]]) -> NormalizedAnswers:
    if not isinstance(response, dict):
        return NormalizedAnswers((), ("response must contain an answers object or array",), "noul")
    answers = response.get("answers")
    answer_kind = type(answers)
    if answer_kind not in FORMATS:
        return NormalizedAnswers((), ("answers must be an object or array",), "noul")
    provider_format = FORMATS[answer_kind]
    return NORMALIZERS[answer_kind](provider_format, response, questions)


def duplicate_answer_names(normalized: NormalizedAnswers) -> tuple[frozenset[str], tuple[str, ...]]:
    names = tuple(name for name, _ in normalized.answers)
    duplicates = frozenset(name for name in dict.fromkeys(names) if names.count(name) > 1)
    duplicate_issues = tuple(
        f"{name}: duplicate answer"
        for index, name in enumerate(names)
        if name in duplicates and name in names[:index]
    )
    return duplicates, duplicate_issues


def validate_answer_type(name: str, answer: NormalizedAnswer, question: dict[str, Any], normalized: NormalizedAnswers) -> tuple[bool, str | None]:
    if answer.answer_type == question["type"]:
        return True, None
    expected_type = normalized.predicate_type if question["type"] == "predicate" else normalized.choice_type
    return False, f"{name}: answer type does not match {expected_type}"


def validate_probability(name: str, value: object) -> tuple[bool, str | None]:
    return (True, None) if probability(value) else (False, f"{name}: invalid or missing probability")


def validate_choice(name: str, answer: NormalizedAnswer, question: dict[str, Any]) -> tuple[bool, tuple[str, ...], dict[str, Any] | None]:
    choices = frozenset(choice["value"] for choice in question["choices"])
    probabilities = dict(answer.probabilities)
    issues = (*answer.malformed_probabilities, *answer.duplicate_probabilities)
    bad = bool(issues)
    if answer.choice not in choices:
        issues += (f"{name}: invalid or missing choice",)
        bad = True
    if set(probabilities) != choices:
        issues += (f"{name}: choice probabilities do not match candidate IDs",)
        bad = True
    invalid = tuple(f"{name}: invalid probability for choice {value}" for value, score in answer.probabilities if value not in choices or not probability(score))
    issues += invalid
    bad = bad or bool(invalid)
    if bad:
        return False, issues, None
    return True, issues, {"choice": answer.choice, "probabilities": probabilities}


def validate_one_answer(name: str, answer: object, question: dict[str, Any], normalized: NormalizedAnswers) -> tuple[dict[str, Any] | None, tuple[str, ...]]:
    if not isinstance(answer, NormalizedAnswer):
        return None, (f"{name}: answer must be an object",)
    type_valid, type_issue = validate_answer_type(name, answer, question, normalized)
    if not type_valid:
        return None, (type_issue,) if type_issue is not None else ()
    if question["type"] == "predicate":
        value_valid, value_issue = validate_probability(name, answer.value)
        return ({"probability": answer.value}, ()) if value_valid else (None, (value_issue,) if value_issue is not None else ())
    choice_valid, choice_issues, result = validate_choice(name, answer, question)
    return (result, choice_issues) if choice_valid else (None, choice_issues)


def validate_answers(normalized: NormalizedAnswers, questions: list[dict[str, Any]]) -> tuple[dict[str, dict[str, Any]], tuple[str, ...]]:
    duplicate_names, duplicate_issues = duplicate_answer_names(normalized)
    found = dict(normalized.answers)
    checked = tuple(
        (
            question["name"],
            *validate_one_answer(question["name"], found[question["name"]], question, normalized),
        )
        if question["name"] in found and question["name"] not in duplicate_names
        else (
            question["name"],
            None,
            (f"{question['name']}: missing answer",) if question["name"] not in found and question["name"] not in duplicate_names else (),
        )
        for question in questions
    )
    valid = {name: answer for name, answer, _ in checked if answer is not None}
    issues = (*normalized.issues, *duplicate_issues, *(issue for _, _, answer_issues in checked for issue in answer_issues))
    return valid, issues


def build_input(region: Region) -> str:
    return f"対象: {region.id}\n以下は入力ファイルそのものの行番号である。unified diff等を含む場合も、ソースファイルの行番号には読み替えない。\n--- 対象領域 ---\n{region.text}\n--- 対象領域ここまで ---"


def build_region_spec(region: Region, principles: list[dict[str, Any]]) -> str:
    generated, _ = make_questions(region, principles)
    questions = [
        {
            "name": question["name"],
            "type": question["type"],
            "instructions": question["instructions"] + " 対象領域は入力中に明示した一つの候補領域に限る。",
        }
        for question in principles
    ] + generated
    return json.dumps({"input": build_input(region), "questions": questions}, ensure_ascii=False)


@dataclass(frozen=True)
class CandidateSummary:
    id: str
    line: int | None
    probability: Any


@dataclass(frozen=True)
class PrincipleSummary:
    name: str
    predicate_probability: Any = None
    chosen_line: int | None = None
    chosen_text: str | None = None
    candidates: tuple[CandidateSummary, ...] = ()
    has_predicate: bool = False
    has_choice: bool = False


@dataclass(frozen=True)
class RegionSummary:
    region: Region
    principles: tuple[PrincipleSummary, ...]


@dataclass(frozen=True)
class Reviewed:
    summary: RegionSummary
    issues: tuple[str, ...]
    stderr: str = ""


@dataclass(frozen=True)
class Failed:
    region: Region
    message: str
    stderr: str = ""


RegionOutcome = Reviewed | Failed


@dataclass(frozen=True)
class Ok:
    value: object
    stderr: str = ""


@dataclass(frozen=True)
class Err:
    message: str
    stderr: str = ""


FoundationResult = Ok | Err


def summarize_principle(name: str, valid: dict[str, dict[str, Any]], region: Region) -> PrincipleSummary:
    predicate_item = valid.get(name)
    location_item = valid.get(f"{name}_location")
    chosen = location_item["choice"] if location_item is not None else None
    chosen_line = None if chosen in (None, UNKNOWN) else int(chosen.rsplit(":L", 1)[1])
    source_lines = tuple(region.text.splitlines())
    chosen_text = UNKNOWN if chosen == UNKNOWN else source_lines[chosen_line - region.start] if chosen_line is not None else None
    candidates = tuple(
        CandidateSummary(
            candidate_id,
            None if candidate_id == UNKNOWN else int(candidate_id.rsplit(":L", 1)[1]),
            score,
        )
        for candidate_id, score in (location_item["probabilities"].items() if location_item is not None else ())
    )
    return PrincipleSummary(
        name=name,
        predicate_probability=predicate_item["probability"] if predicate_item is not None else None,
        chosen_line=chosen_line,
        chosen_text=chosen_text,
        candidates=candidates,
        has_predicate=predicate_item is not None,
        has_choice=location_item is not None,
    )


def summarize_region(region: Region, principles: list[dict[str, Any]], valid: dict[str, dict[str, Any]]) -> RegionSummary:
    return RegionSummary(region, tuple(summarize_principle(item["name"], valid, region) for item in principles))


def render_region_display(summary: RegionSummary) -> tuple[str, ...]:
    region_label = f"L{summary.region.start}-L{summary.region.end}"
    return tuple(
        line
        for principle in summary.principles
        for line in (
            *((f"{region_label} {principle.name} predicate: {principle.predicate_probability}",) if principle.has_predicate else ()),
            *((f"  chosen: unknown {principle.chosen_text!r}" if principle.chosen_line is None else f"  chosen: L{principle.chosen_line} {principle.chosen_text!r}",) if principle.has_choice else ()),
            *(("  top candidates: " + ", ".join(f"L{candidate.line} {candidate.probability}" for candidate in sorted((candidate for candidate in principle.candidates if candidate.line is not None), key=lambda candidate: candidate.probability, reverse=True)[:3]),) if principle.has_choice else ()),
        )
    )


def summary_region_json(summary: RegionSummary) -> dict[str, Any]:
    principles = {
        item.name: {
            **({"predicate_probability": item.predicate_probability} if item.has_predicate else {}),
            **({
                "chosen": {"line": item.chosen_line, "text": item.chosen_text},
                "candidates": [
                    {"id": candidate.id, "line": candidate.line, "probability": candidate.probability}
                    for candidate in item.candidates
                ],
            } if item.has_choice else {}),
        }
        for item in summary.principles
        if item.has_predicate or item.has_choice
    }
    return {"region": {"start_line": summary.region.start, "end_line": summary.region.end}, "principles": principles}


def build_output(input_path: Path, provider: str | None, summaries: tuple[RegionSummary, ...]) -> dict[str, Any]:
    return {
        "input_path": str(input_path.resolve()),
        "provider": provider,
        "all_candidate_probabilities_included": True,
        "regions": [summary_region_json(summary) for summary in summaries],
    }


def call_foundation(executable: str, provider: str | None, spec: str, region: Region) -> FoundationResult:
    if len(spec.encode("utf-8")) > 4 * 1024 * 1024:
        return Err(f"未確認: spec が4 MiBの上限を超えるため領域を送信できない ({region.id})")
    command = [executable, "decide"]
    if provider is not None:
        command.extend(("--provider", provider))
    command.extend(("--spec", "-"))
    try:
        result = subprocess.run(command, input=spec, capture_output=True, text=True, check=False)
    except OSError as error:
        return Err(f"未確認: foundation decide を起動できない ({region.id}): {error}")
    if result.returncode != 0:
        return Err(f"未確認: foundation decide が終了コード {result.returncode} を返した ({region.id})", result.stderr)
    try:
        return Ok(json.loads(result.stdout), result.stderr)
    except json.JSONDecodeError as error:
        return Err(f"未確認: 応答が不正 ({region.id}): {error}", result.stderr)


def review_region(executable: str, provider: str | None, region: Region, principles: list[dict[str, Any]]) -> RegionOutcome:
    spec = build_region_spec(region, principles)
    called = call_foundation(executable, provider, spec, region)
    if isinstance(called, Err):
        return Failed(region, called.message, called.stderr)
    questions, _ = make_questions(region, principles)
    all_questions = tuple(
        {**question, "instructions": question["instructions"] + " 対象領域は入力中に明示した一つの候補領域に限る。"}
        for question in principles
    ) + tuple(questions)
    normalized = normalize_answers(called.value, list(all_questions))
    valid, issues = validate_answers(normalized, list(all_questions))
    return Reviewed(summarize_region(region, principles, valid), issues, called.stderr)


def outcome_exit_code(outcomes: tuple[RegionOutcome, ...]) -> int:
    return int(any(isinstance(outcome, Failed) or bool(outcome.issues) for outcome in outcomes))


def outcome_errors(outcomes: tuple[RegionOutcome, ...]) -> tuple[str, ...]:
    return tuple(
        message
        for outcome in outcomes
        for message in (
            *((outcome.stderr,) if outcome.stderr else ()),
            *((outcome.message,) if isinstance(outcome, Failed) else ()),
            *((f"未確認 ({outcome.summary.region.id}): " + "; ".join(outcome.issues),) if isinstance(outcome, Reviewed) and outcome.issues else ()),
        )
    )


def render_next_steps(principles: list[dict[str, Any]]) -> tuple[str, ...]:
    return (
        "次の手順:",
        "1. 各原則の chosen の行と前後を実際に読む。",
        "2. 下記の原則別の確認内容に従い、問題かどうかを自分で判断する。",
        "3. 問題なら修正案を出す。問題でなければ理由を一言添えて無視する。",
        "確率と選択位置は問題の証明ではない。判断結果だけで commit や push を止めない。",
        *(f"{principle['name']}: {principle['next']}" for principle in principles),
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input_file", type=Path)
    parser.add_argument("--provider", choices=("typesafe", "microsoft", "openai", "openai-codex"))
    parser.add_argument("--out", type=Path, help="出力JSONファイルのパス")
    args = parser.parse_args()
    try:
        input_text = args.input_file.read_text(encoding="utf-8")
        regions = make_regions(args.input_file, input_text)
    except (OSError, UnicodeError) as error:
        print(f"未確認: 入力ファイルを読み込めない: {error}", file=sys.stderr)
        return 1
    try:
        principles = json.loads((SKILL_DIR / "questions.json").read_text(encoding="utf-8"))["dev"]
    except (OSError, UnicodeError, json.JSONDecodeError, KeyError, TypeError) as error:
        print(f"未確認: 質問セットを読み込めない: {error}", file=sys.stderr)
        return 1
    executable = shutil.which("foundation")
    if executable is None:
        print("未確認: foundation が PATH に見つからない", file=sys.stderr)
        return 1
    if not regions:
        print("入力ファイルは空で、レビュー対象の行がない。")
        return 0

    outcomes = tuple(review_region(executable, args.provider, region, principles) for region in regions)
    successful = tuple(outcome.summary for outcome in outcomes if isinstance(outcome, Reviewed))
    output_error = None
    output_path = None
    if successful:
        output = build_output(args.input_file, args.provider, successful)
        output_path = args.out or Path(tempfile.gettempdir()) / f"decision-review-{time.time_ns()}-{os.getpid()}.json"
        try:
            output_path.parent.mkdir(parents=True, exist_ok=True)
            output_path.write_text(json.dumps(output, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        except OSError as error:
            output_error = f"未確認: 結果JSONを書き込めない: {error}"

    for message in outcome_errors(outcomes):
        print(message, file=sys.stderr, end="" if message.endswith("\n") else "\n")
    if output_error is not None:
        print(output_error, file=sys.stderr)
        return 1
    if output_path is not None:
        print(output_path.resolve())
        print(f"入力: {args.input_file.resolve()}")
        print("JSONには全ての候補確率を含む。stdoutの候補表示は各原則の上位3行のみである。")
        print("\n".join(line for outcome in outcomes if isinstance(outcome, Reviewed) for line in render_region_display(outcome.summary)))
    if successful:
        print("\n".join(render_next_steps(principles)))
    return outcome_exit_code(outcomes)


if __name__ == "__main__":
    sys.exit(main())
