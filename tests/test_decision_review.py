import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
SKILL = ROOT / "skills" / "decision-review"
RUN_SCRIPT = SKILL / "run.py"
SPEC_SCRIPT = SKILL / "spec.py"


def run_spec(kind: str, source: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-I", str(SPEC_SCRIPT), kind, str(source)], check=False, capture_output=True, text=True)


def make_fake_foundation(directory: Path) -> Path:
    executable = directory / "foundation"
    executable.write_text(
        "#!/usr/bin/env python3\n"
        "import json, os, pathlib, sys\n"
        "payload=json.loads(sys.stdin.read())\n"
        "path=pathlib.Path(os.environ['FAKE_CAPTURE'])\n"
        "provider=sys.argv[sys.argv.index('--provider')+1] if '--provider' in sys.argv else None\n"
        "format_kind={'typesafe':'dict','microsoft':'dict','openai':'list','openai-codex':'list'}.get(provider, os.environ.get('FAKE_FORMAT','dict'))\n"
        "payload['_argv']=sys.argv[1:]\n"
        "with path.open('a', encoding='utf-8') as f: f.write(json.dumps(payload, ensure_ascii=False)+'\\n')\n"
        "answers={} if format_kind=='dict' else []\n"
        "for q in payload['questions']:\n"
        " name=q['name']; kind=q['type']\n"
        " if os.environ.get('FAKE_PARTIAL') and name.endswith('_location'): continue\n"
        " if kind=='predicate': a={'type':'noul','noul':1.0 if os.environ.get('FAKE_LOW') else 0.0} if format_kind=='dict' else {'name':name,'type':'predicate','probability':1.0 if os.environ.get('FAKE_LOW') else 0.0}\n"
        " else:\n"
        "  ids=[c['value'] for c in q['choices']]; selected=ids[0]\n"
        "  a={'type':'choice','choice':selected,'confidence':1.0,'probabilities':{x:(1.0 if x==selected else 0.0) for x in ids}} if format_kind=='dict' else {'name':name,'type':'choice','choice':selected,'probabilities':[{'value':x,'probability':(1.0 if x==selected else 0.0)} for x in ids]}\n"
        " if isinstance(answers,dict): answers[name]=a\n"
        " else: answers.append(a)\n"
        "mode=os.environ.get('FAKE_MODE','')\n"
        "if mode=='duplicate_answer' and isinstance(answers,list): answers.append(answers[0].copy())\n"
        "if mode=='duplicate_probability' and isinstance(answers,list):\n"
        " a=next(x for x in answers if x['type']=='choice'); a['probabilities'].append(a['probabilities'][0].copy())\n"
        "if mode=='invalid_probability':\n"
        " a=next(x for x in answers if x['type']=='predicate'); a['probability']=1.2\n"
        "if mode=='unknown_metadata': answers.append({'name':'metadata','type':'metadata','value':'ignored'})\n"
        "print('not json' if mode=='malformed_json' else json.dumps({'answers':answers,'metadata':{'ignored':True}}, ensure_ascii=False))\n"
        "sys.exit(int(os.environ.get('FAKE_EXIT','0')))\n",
        encoding="utf-8",
    )
    executable.chmod(0o755)
    return executable


def run_review(tmp_path: Path, provider: str | None, text: str, *, partial: bool = False, exit_code: int = 0, mode: str = "", format_kind: str = "dict", low_probability: bool = False) -> tuple[subprocess.CompletedProcess[str], list[dict[str, Any]]]:
    tmp_path.mkdir(parents=True, exist_ok=True)
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    make_fake_foundation(bin_dir)
    source = tmp_path / "input.src"
    source.write_text(text, encoding="utf-8")
    capture = tmp_path / "capture.jsonl"
    env = {**os.environ, "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}", "FAKE_CAPTURE": str(capture), "FAKE_PARTIAL": "1" if partial else "", "FAKE_EXIT": str(exit_code), "FAKE_MODE": mode, "FAKE_FORMAT": format_kind, "FAKE_LOW": "1" if low_probability else "", "TMPDIR": str(tmp_path)}
    command = [sys.executable, "-I", str(RUN_SCRIPT)]
    if provider is not None:
        command.extend(("--provider", provider))
    command.append(str(source))
    result = subprocess.run(command, env=env, check=False, capture_output=True, text=True)
    captured = [json.loads(line) for line in capture.read_text(encoding="utf-8").splitlines()] if capture.exists() else []
    return result, captured


def test_existing_spec_command_remains_supported(tmp_path: Path) -> None:
    source = tmp_path / "source.txt"
    source.write_text("code", encoding="utf-8")
    result = run_spec("dev", source)
    assert result.returncode == 0
    payload = json.loads(result.stdout)
    assert payload["input"] == "code"
    assert all(q["type"] == "predicate" for q in payload["questions"])


def test_dev_question_set_keeps_all_six_predicates_and_instructions() -> None:
    question_sets = json.loads((SKILL / "questions.json").read_text(encoding="utf-8"))
    assert set(question_sets) == {"dev"}
    assert {question["name"] for question in question_sets["dev"]} == {
        "effects_mixed_with_decisions",
        "implicit_or_invalid_states",
        "expected_failure_hidden",
        "branching_not_exhaustive",
        "function_has_multiple_responsibilities",
        "shared_mutable_state",
    }
    shared_state = next(question for question in question_sets["dev"] if question["name"] == "shared_mutable_state")
    assert "純粋" in shared_state["instructions"]


def test_actual_location_questions_and_probability_output_for_each_provider(tmp_path: Path) -> None:
    for provider in ("typesafe", "microsoft", "openai", "openai-codex"):
        result, captured = run_review(tmp_path / provider, provider, "fn main() {}\nlet value = 1;\n")
        assert result.returncode == 0, result.stderr
        payload = captured[0]
        assert payload["_argv"] == ["decide", "--provider", provider, "--spec", "-"]
        questions = payload["questions"]
        assert len(questions) == 12
        choices = [q for q in questions if q["type"] == "choice"]
        assert len(choices) == 6
        assert all(len(q["choices"]) == 2 and all(choice["value"] != "unknown" for choice in q["choices"]) for q in choices)
        source_id = choices[0]["choices"][0]["value"]
        assert source_id.endswith("input.src:L1")
        assert "  chosen: L1 'fn main() {}'" in result.stdout
        assert "  top candidates: L1 1.0" in result.stdout
        assert "predicate: 0.0" in result.stdout
        assert "choice: " not in result.stdout
        assert "JSONには全ての候補確率を含む" in result.stdout
        output_path = Path(result.stdout.splitlines()[0])
        assert output_path.is_absolute() and output_path.exists()
        output = json.loads(output_path.read_text(encoding="utf-8"))
        assert output["provider"] == provider
        assert len(output["regions"][0]["principles"]) == 6
        assert all(len(item["candidates"]) == 2 for item in output["regions"][0]["principles"].values())
        assert str(tmp_path / provider / "input.src") in result.stdout
        assert result.stdout.count(str(tmp_path / provider / "input.src")) == 1
        assert "input.src:L" not in result.stdout


def test_provider_omission_uses_foundation_default_and_response_shape(tmp_path: Path) -> None:
    for format_kind in ("dict", "list"):
        result, captured = run_review(tmp_path / format_kind, None, "alpha\nbeta\n", format_kind=format_kind)
        assert result.returncode == 0, result.stderr
        assert captured[0]["_argv"] == ["decide", "--spec", "-"]
        output_path = Path(result.stdout.splitlines()[0])
        output = json.loads(output_path.read_text(encoding="utf-8"))
        assert output["provider"] is None
        assert len(output["regions"][0]["principles"]) == 6


def test_json_keeps_all_candidate_probabilities_and_stdout_avoids_repeated_paths(tmp_path: Path) -> None:
    result, _ = run_review(tmp_path, "openai", "alpha\nbeta\n")
    assert result.returncode == 0, result.stderr
    lines = result.stdout.splitlines()
    output_path = Path(lines[0])
    assert output_path.is_absolute() and output_path.exists()
    output = json.loads(output_path.read_text(encoding="utf-8"))
    principles = output["regions"][0]["principles"]
    assert len(principles) == 6
    for entry in principles.values():
        assert len(entry["candidates"]) == 2
        assert {candidate["line"] for candidate in entry["candidates"]} == {1, 2}
        assert all("probability" in candidate for candidate in entry["candidates"])
    assert "JSONには全ての候補確率を含む" in result.stdout
    assert result.stdout.count(str(tmp_path / "input.src")) == 1
    assert "input.src:L" not in result.stdout
    assert "top candidates: L1 1.0, L2 0.0" in result.stdout


def test_regions_cover_all_lines_with_original_line_mapping_and_context(tmp_path: Path) -> None:
    lines = [f"line-{number}" for number in range(1, 83)]
    result, captured = run_review(tmp_path, "typesafe", "\n".join(lines) + "\n")
    assert result.returncode == 0, result.stderr
    assert len(captured) == 3
    inputs = [item["input"] for item in captured]
    assert "L1-L40" in inputs[0] and "line-1" in inputs[0] and "line-40" in inputs[0]
    assert "L41-L80" in inputs[1] and "line-41" in inputs[1] and "line-80" in inputs[1]
    assert "L81-L82" in inputs[2] and "line-81" in inputs[2] and "line-82" in inputs[2]
    assert all("ソースファイルの行番号には読み替えない" in text for text in inputs)


def test_each_location_question_offers_exact_lines_and_uses_its_principle(tmp_path: Path) -> None:
    result, captured = run_review(tmp_path, "openai", "alpha\nbeta\n")
    assert result.returncode == 0, result.stderr
    questions = captured[0]["questions"]
    predicates = [question for question in questions if question["type"] == "predicate"]
    locations = [question for question in questions if question["type"] == "choice"]
    assert len(locations) == len(predicates) == 6
    for predicate, location in zip(predicates, locations, strict=True):
        candidates = location["choices"]
        assert [candidate["value"].rsplit(":L", 1)[1] for candidate in candidates] == ["1", "2"]
        assert [candidate["description"].rsplit(" — ", 1)[1] for candidate in candidates] == ["'alpha'", "'beta'"]
        assert all(candidate["value"] != "unknown" for candidate in candidates)
        assert location["instructions"].startswith(predicate["instructions"].split(" 対象領域", 1)[0])
        assert "最も当てはまる行を一つ選ぶ" in location["instructions"]
        assert "確率が低くても一つ選ぶ" in location["instructions"]
        assert "unknown" not in location["instructions"]
    assert len({question["instructions"] for question in locations}) == 6
    assert "chosen: L1 'alpha'" in result.stdout


def test_one_line_region_appends_unknown_choice(tmp_path: Path) -> None:
    result, captured = run_review(tmp_path, "openai", "alpha\n")
    assert result.returncode == 0, result.stderr
    locations = [question for question in captured[0]["questions"] if question["type"] == "choice"]
    assert len(locations) == 6
    for location in locations:
        candidates = location["choices"]
        assert [candidate["value"].rsplit(":L", 1)[1] if candidate["value"] != "unknown" else "unknown" for candidate in candidates] == ["1", "unknown"]
        assert "unknown を選ぶ" in location["instructions"]


def test_partial_response_preserves_predicates_and_fails_unconfirmed(tmp_path: Path) -> None:
    result, _ = run_review(tmp_path, "typesafe", "let x = 1;", partial=True)
    assert result.returncode != 0
    assert "predicate: 0.0" in result.stdout
    assert "未確認" in result.stderr
    assert "missing answer" in result.stderr


def test_failed_call_is_unconfirmed_and_nonzero(tmp_path: Path) -> None:
    result, _ = run_review(tmp_path, "typesafe", "let x = 1;", exit_code=2)
    assert result.returncode != 0
    assert "未確認" in result.stderr
    assert result.stdout == ""


def test_empty_input_has_no_fake_source_line_and_is_supported(tmp_path: Path) -> None:
    result, captured = run_review(tmp_path, "openai", "")
    assert result.returncode == 0, result.stderr
    assert captured == []
    assert "空" in result.stdout
    assert "L0" not in result.stdout + result.stderr


def test_multiple_languages_are_treated_as_plain_text(tmp_path: Path) -> None:
    source = "#include <stdio.h>\nfn main() { println!(\"hi\"); }\nconst x = 1;\n"
    result, captured = run_review(tmp_path, "openai", source)
    assert result.returncode == 0, result.stderr
    assert "#include <stdio.h>" in captured[0]["input"]
    assert "println!" in captured[0]["input"]
    assert "const x = 1" in captured[0]["input"]


def test_unknown_question_set_fails_without_emitting_a_spec(tmp_path: Path) -> None:
    source = tmp_path / "input.txt"
    source.write_text("input", encoding="utf-8")
    result = run_spec("unknown", source)
    assert result.returncode == 2
    assert result.stdout == ""
    assert "usage:" in result.stderr


def test_duplicate_answers_invalid_probabilities_and_unknown_fields(tmp_path: Path) -> None:
    duplicate, _ = run_review(tmp_path / "duplicate", "openai", "x", mode="duplicate_answer")
    invalid, _ = run_review(tmp_path / "invalid", "openai", "x", mode="invalid_probability")
    metadata, _ = run_review(tmp_path / "metadata", "openai", "x", mode="unknown_metadata")
    assert duplicate.returncode != 0 and "duplicate answer" in duplicate.stderr
    assert "effects_mixed_with_decisions predicate" not in duplicate.stdout
    assert invalid.returncode != 0 and "invalid or missing probability" in invalid.stderr
    assert metadata.returncode == 0, metadata.stderr


def test_duplicate_choice_probabilities_invalidate_answer(tmp_path: Path) -> None:
    result, _ = run_review(tmp_path, "openai", "x", mode="duplicate_probability")
    assert result.returncode != 0 and "duplicate probability" in result.stderr


def test_malformed_json_is_unconfirmed_and_installed_skill_works_outside_repo(tmp_path: Path) -> None:
    malformed, _ = run_review(tmp_path / "malformed", "openai", "x", mode="malformed_json")
    assert malformed.returncode != 0 and malformed.stdout == ""
    assert "応答が不正" in malformed.stderr
    installed = tmp_path / "home" / "foundation" / "skills" / "decision-review"
    installed.mkdir(parents=True)
    shutil.copy2(RUN_SCRIPT, installed / "run.py")
    shutil.copy2(SKILL / "questions.json", installed / "questions.json")
    source = tmp_path / "installed.txt"
    source.write_text("installed", encoding="utf-8")
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    make_fake_foundation(bin_dir)
    env = {**os.environ, "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}", "FAKE_CAPTURE": str(tmp_path / "installed.jsonl")}
    result = subprocess.run([sys.executable, "-I", str(installed / "run.py"), str(source)], cwd=tmp_path, env=env, check=False, capture_output=True, text=True)
    assert result.returncode == 0, result.stderr
    assert "installed.txt" in result.stdout


def test_next_steps_are_stdout_suffix_and_include_every_principle(tmp_path: Path) -> None:
    result, _ = run_review(tmp_path, "openai", "alpha\\nbeta\\n")
    assert result.returncode == 0, result.stderr
    principles = json.loads((SKILL / "questions.json").read_text(encoding="utf-8"))["dev"]
    common = [
        "次の手順:",
        "1. 各原則の chosen の行と前後を実際に読む。",
        "2. 下記の原則別の確認内容に従い、問題かどうかを自分で判断する。",
        "3. 問題なら修正案を出す。問題でなければ理由を一言添えて無視する。",
        "確率と選択位置は問題の証明ではない。判断結果だけで commit や push を止めない。",
    ]
    expected = common + [f"{item['name']}: {item['next']}" for item in principles]
    assert result.stdout.splitlines()[-len(expected):] == expected


def test_next_steps_are_absent_for_empty_input_and_unreviewed_nonzero(tmp_path: Path) -> None:
    empty, _ = run_review(tmp_path / "empty", "openai", "")
    failed, _ = run_review(tmp_path / "failed", "openai", "alpha", exit_code=2)
    assert "次の手順:" not in empty.stdout
    assert "次の手順:" not in failed.stdout
    assert failed.returncode != 0


def test_next_steps_do_not_depend_on_probability(tmp_path: Path) -> None:
    usual, _ = run_review(tmp_path / "usual", "openai", "alpha", low_probability=False)
    low, _ = run_review(tmp_path / "low", "openai", "alpha", low_probability=True)
    assert usual.returncode == low.returncode == 0
    usual_steps = usual.stdout[usual.stdout.index("次の手順:"):]
    low_steps = low.stdout[low.stdout.index("次の手順:"):]
    assert usual_steps == low_steps
    assert sum(line.count(": ") for line in low_steps.splitlines()[5:]) == 6
    assert "predicate: 0.0" in usual.stdout
    assert "predicate: 1.0" in low.stdout


def test_decide_spec_excludes_next_metadata(tmp_path: Path) -> None:
    _, captured = run_review(tmp_path, "openai", "alpha")
    assert captured
    assert all("next" not in question for question in captured[0]["questions"])
