import json
import shutil
import unittest

from hermes_runtime import BINARY_PATH, IsolatedHermesHome, invoke_hook, registered_hooks


class StopSessionExtensionTests(unittest.TestCase):
    def setUp(self):
        self.runtime = IsolatedHermesHome(enable_foundation=True)
        self.runtime.__enter__()
        self.addCleanup(self.runtime.__exit__, None, None, None)
        self.assertTrue(BINARY_PATH.is_file(), "build foundation before running this suite")
        binary = self.runtime.bin / "foundation"
        shutil.copy2(BINARY_PATH, binary)
        binary.chmod(0o755)

    def test_post_llm_call_filters_path_content_from_summary_and_evaluation_metadata(self):
        self.assertIn("post_llm_call", registered_hooks())
        history = [
            {"role": "user", "content": f"private user {i} /home/private-{i}"}
            for i in range(9)
        ] + [{"role": "user", "content": "Please test the safe synthetic user item"}]
        assistant_response = "private assistant response /home/private-assistant"
        summary = self.runtime.home / "plugin-data/foundation/session-summary.jsonl"
        summary.parent.mkdir(parents=True, exist_ok=True)
        (summary.parent / "session-summary.enabled").write_text("", encoding="utf-8")
        invoke_hook(
            "post_llm_call",
            session_id="session-1",
            conversation_history=history,
            assistant_response=assistant_response,
            model="test-model",
            platform="cli",
        )
        evaluation = self.runtime.home / "plugin-data/foundation/session-evaluation.jsonl"
        record = json.loads(summary.read_text(encoding="utf-8").splitlines()[0])
        evaluation_text = evaluation.read_text(encoding="utf-8")
        marker = json.loads(evaluation_text.splitlines()[0])
        self.assertEqual(record["event"], "stop:session-end")
        self.assertIn("Purpose:", record["summary"])
        self.assertIn("Work: Please test the safe synthetic user item", record["summary"])
        self.assertEqual(marker["user_message_count"], 10)
        self.assertEqual(marker["status"], "eligible_for_manual_review")
        summary_text = summary.read_text(encoding="utf-8")
        for excluded in (
            *(f"private user {i}" for i in range(9)),
            "/home/private-",
            assistant_response,
        ):
            self.assertNotIn(excluded, summary_text)
        self.assertNotIn("safe synthetic user item", evaluation_text)
        self.assertNotIn("private user", evaluation_text)
        self.assertNotIn(assistant_response, evaluation_text)


if __name__ == "__main__":
    unittest.main()
