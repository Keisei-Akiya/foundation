import importlib.util
import json
import sys
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[1]
EVAL_PATH = ROOT / "tools/focus-eval/eval.py"
SPEC = importlib.util.spec_from_file_location("focus_eval", EVAL_PATH)
focus_eval = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(focus_eval)


def test_run_refuses_to_overwrite_existing_results(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    output = tmp_path / "existing-results.json"
    original = '{"keep": "existing evaluation"}\n'
    output.write_text(original, encoding="utf-8")
    monkeypatch.setattr(
        sys,
        "argv",
        [str(EVAL_PATH), "--run", "--results", str(output)],
    )

    def unexpected_command(*_args: object, **_kwargs: object) -> dict:
        pytest.fail("must refuse before invoking foundation")

    monkeypatch.setattr(focus_eval, "command", unexpected_command)

    assert focus_eval.main() == 1
    assert output.read_text(encoding="utf-8") == original


@pytest.mark.parametrize("error_index", [0, -1], ids=["before-last", "last"])
def test_run_records_error_as_incomplete_and_exits_nonzero(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, error_index: int
) -> None:
    records = focus_eval.load_dataset(focus_eval.DATASET)
    error_id = records[error_index]["id"]
    dataset = tmp_path / "synthetic.jsonl"
    dataset.write_text(
        "".join(json.dumps(record) + "\n" for record in records), encoding="utf-8"
    )
    output = tmp_path / "run.json"
    monkeypatch.setattr(focus_eval, "DATASET", dataset)
    monkeypatch.setattr(sys, "argv", [str(EVAL_PATH), "--run", "--results", str(output)])

    def offline_command(_binary: str, args: list[str], payload: dict) -> dict:
        if args == ["focus", "--dry-run"]:
            return {
                "input": payload,
                "questions": [{"name": name} for name in focus_eval.FOCI],
            }
        if args == ["decide", "--dry-run"]:
            return {
                "url": "https://offline.invalid",
                "body": {
                    "model": "test-model",
                    "input": [{"content": [{"data": payload["input"]}]}],
                },
            }
        assert args == ["focus"]
        if payload["user_message"] == next(
            record["user_message"] for record in records if record["id"] == error_id
        ):
            raise focus_eval.EvalError("offline simulated failure")
        return {
            "route": "hint",
            "focus": "inspect",
            "probabilities": {
                "inspect": 0.9,
                "implement": 0.02,
                "verify": 0.02,
                "answer": 0.02,
            },
        }

    monkeypatch.setattr(focus_eval, "command", offline_command)

    assert focus_eval.main() == 1
    report = json.loads(output.read_text(encoding="utf-8"))
    assert report["complete"] is False
    assert report["counts"]["error"] == 1
    assert any(row["outcome"] == "error" for row in report["rows"])
    if error_index == -1:
        assert report["rows"][-1]["outcome"] == "error"
