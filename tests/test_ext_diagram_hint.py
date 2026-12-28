from __future__ import annotations

import importlib.util
from pathlib import Path
from typing import Any


_HOOK_PATH = (
    Path(__file__).resolve().parents[1]
    / "adapters/hermes/plugin/hooks_ext/diagram_hint.py"
)
_SPEC = importlib.util.spec_from_file_location("diagram_hint", _HOOK_PATH)
assert _SPEC and _SPEC.loader
_DIAGRAM_HINT = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(_DIAGRAM_HINT)


def test_diagram_hint_is_added_for_human_replies():
    registered: dict[str, Any] = {}

    class Context:
        def register_hook(self, name, callback):
            registered[name] = callback

    _DIAGRAM_HINT.register(Context(), object())
    result = registered["pre_llm_call"](session_id="human-session")
    assert "diagram-messaging" in result["context"]


def test_diagram_hint_skips_child_sessions_and_subagents():
    registered: dict[str, Any] = {}

    class Context:
        def register_hook(self, name, callback):
            registered[name] = callback

    _DIAGRAM_HINT.register(Context(), object())
    hook = registered["pre_llm_call"]
    assert hook(parent_session_id="parent") is None
    assert hook(platform="subagent") is None


def _hooks(core: Any) -> dict[str, Any]:
    registered: dict[str, Any] = {}

    class Context:
        def register_hook(self, name, callback):
            registered[name] = callback

    _DIAGRAM_HINT.register(Context(), core)
    return registered


class _Core:
    def __init__(self, result):
        self.result = result
        self.calls: list[tuple[str, dict[str, Any]]] = []

    def run_subcommand(self, name, payload):
        self.calls.append((name, payload))
        return self.result


def test_app_replies_are_rewritten_by_the_binary():
    core = _Core({"text": "replaced"})
    hooks = _hooks(core)
    assert "```flow" in hooks["pre_llm_call"](platform="desktop")["context"]
    assert hooks["transform_llm_output"](platform="desktop", response_text="```tree") == "replaced"
    assert core.calls == [("reply-diagrams", {"response_text": "```tree"})]


def test_other_platforms_and_failures_keep_the_reply():
    core = _Core(None)
    hooks = _hooks(core)
    assert "```flow" not in hooks["pre_llm_call"](platform="discord")["context"]
    assert hooks["transform_llm_output"](platform="discord", response_text="```tree") is None
    assert core.calls == []
    assert hooks["transform_llm_output"](platform="desktop", response_text="```tree") is None
