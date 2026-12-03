import json
import subprocess
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
SKILL = ROOT / "skills/diagram-type-selection"
SPEC = SKILL / "spec.py"
QUESTIONS = json.loads((SKILL / "questions.json").read_text(encoding="utf-8"))


class DiagramTypeSelectionTests(unittest.TestCase):
    def run_spec(self, *args):
        return subprocess.run(
            ["python3", "-I", str(SPEC), *map(str, args)],
            capture_output=True,
            text=True,
            check=False,
        )

    def write_json(self, directory, name, value):
        path = Path(directory) / name
        path.write_text(json.dumps(value), encoding="utf-8")
        return path

    def test_category_spec_uses_configured_choices(self):
        with tempfile.TemporaryDirectory() as directory:
            request = Path(directory) / "request.txt"
            request.write_text("相談内容", encoding="utf-8")
            result = self.run_spec("category", request)

        self.assertEqual(result.returncode, 0, result.stderr)
        spec = json.loads(result.stdout)
        question = spec["questions"][0]
        self.assertEqual(question["choices"], QUESTIONS["category"]["choices"])
        self.assertEqual(spec["input"]["request"], "相談内容")

    def test_type_spec_for_hierarchy_contains_tree(self):
        with tempfile.TemporaryDirectory() as directory:
            request = Path(directory) / "request.txt"
            request.write_text("理由を整理", encoding="utf-8")
            result = self.run_spec("type", "hierarchy", request)

        self.assertEqual(result.returncode, 0, result.stderr)
        spec = json.loads(result.stdout)
        self.assertEqual(spec["questions"][0]["choices"], QUESTIONS["type"]["hierarchy"]["choices"])
        self.assertEqual(spec["input"]["category"], "hierarchy")

    def test_type_spec_for_flow_contains_configured_choices(self):
        with tempfile.TemporaryDirectory() as directory:
            request = Path(directory) / "request.txt"
            request.write_text("手順または登場者間の順序付きメッセージ", encoding="utf-8")
            result = self.run_spec("type", "flow", request)

        self.assertEqual(result.returncode, 0, result.stderr)
        spec = json.loads(result.stdout)
        choices = spec["questions"][0]["choices"]
        self.assertEqual(choices, QUESTIONS["type"]["flow"]["choices"])
        self.assertEqual(spec["input"]["category"], "flow")
        self.assertEqual({choice["value"] for choice in choices}, {"sequence", "flow", "none"})

    def test_type_spec_for_contrast_contains_quadrant(self):
        with tempfile.TemporaryDirectory() as directory:
            request = Path(directory) / "request.txt"
            request.write_text("対比", encoding="utf-8")
            result = self.run_spec("type", "contrast", request)

        self.assertEqual(result.returncode, 0, result.stderr)
        spec = json.loads(result.stdout)
        self.assertEqual(spec["questions"][0]["choices"], QUESTIONS["type"]["contrast"]["choices"])
        self.assertEqual(spec["input"]["category"], "contrast")
        self.assertEqual({choice["value"] for choice in QUESTIONS["type"]["contrast"]["choices"]}, {"table", "quadrant", "none"})

    def test_resolve_accepts_valid_choice_results(self):
        with tempfile.TemporaryDirectory() as directory:
            category = self.write_json(
                directory,
                "category.json",
                {"answers": {"category": {"type": "choice", "choice": "hierarchy"}}},
            )
            diagram_type = self.write_json(
                directory,
                "type.json",
                {"answers": {"diagram_type": {"type": "choice", "choice": "tree"}}},
            )
            category_result = self.run_spec("resolve", "category", category)
            type_result = self.run_spec("resolve", "type", diagram_type)

        self.assertEqual((category_result.returncode, category_result.stdout), (0, "hierarchy\n"))
        self.assertEqual((type_result.returncode, type_result.stdout), (0, "tree\n"))

    def test_resolve_accepts_openai_raw_choice_array(self):
        with tempfile.TemporaryDirectory() as directory:
            result_file = self.write_json(
                directory,
                "openai.json",
                {"answers": [{"name": "category", "type": "choice", "choice": "flow"}]},
            )
            result = self.run_spec("resolve", "category", result_file)

        self.assertEqual((result.returncode, result.stdout), (0, "flow\n"))

    def test_resolve_rejects_invalid_choices_and_failed_results(self):
        with tempfile.TemporaryDirectory() as directory:
            invalid = self.write_json(
                directory,
                "invalid.json",
                {"answers": {"category": {"type": "choice", "choice": "unsupported"}}},
            )
            failed = self.write_json(directory, "failed.json", {"error": "provider failed"})
            invalid_result = self.run_spec("resolve", "category", invalid)
            failed_result = self.run_spec("resolve", "category", failed)

        self.assertEqual((invalid_result.returncode, invalid_result.stdout), (0, "none\n"))
        self.assertEqual((failed_result.returncode, failed_result.stdout), (0, "none\n"))

    def test_resolve_rejects_malformed_response(self):
        with tempfile.TemporaryDirectory() as directory:
            malformed = Path(directory) / "malformed.json"
            malformed.write_text('{"answers":', encoding="utf-8")
            missing_type = self.write_json(
                directory,
                "missing-type.json",
                {"answers": {"category": {"choice": "hierarchy"}}},
            )
            malformed_result = self.run_spec("resolve", "category", malformed)
            missing_type_result = self.run_spec("resolve", "category", missing_type)

        self.assertEqual((malformed_result.returncode, malformed_result.stdout), (0, "none\n"))
        self.assertEqual((missing_type_result.returncode, missing_type_result.stdout), (0, "none\n"))

    def test_resolve_unreadable_result_returns_none(self):
        result = self.run_spec("resolve", "category", "/nonexistent/result.json")

        self.assertEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "none\n")

    def test_invalid_arguments_print_usage_and_exit_two(self):
        result = self.run_spec("unknown")

        self.assertEqual(result.returncode, 2)
        self.assertEqual(result.stdout, "")
        self.assertIn("usage:", result.stderr)


if __name__ == "__main__":
    unittest.main()
