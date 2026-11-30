from __future__ import annotations

import importlib.util
import os
import sys
import types
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest


EXTENSION = (
    Path(__file__).resolve().parents[1]
    / "adapters/hermes/plugin/hooks_ext/pre_push_rebase.py"
)


class Hooks:
    def __init__(self) -> None:
        self.callbacks: dict[str, Any] = {}

    def register_hook(self, event: str, callback: Any) -> None:
        self.callbacks[event] = callback


def load_hook(response: Any = None, error: Exception | None = None):
    profiles = types.ModuleType("hermes_cli.profiles")
    setattr(
        profiles,
        "current_profile_name",
        lambda default="default": os.environ.get(
            "HERMES_PROFILE_NAME", os.environ.get("HERMES_PROFILE", default)
        ),
    )
    hermes_cli = types.ModuleType("hermes_cli")
    hermes_cli.__path__ = []
    sys.modules["hermes_cli"] = hermes_cli
    sys.modules["hermes_cli.profiles"] = profiles

    spec = importlib.util.spec_from_file_location("pre_push_rebase_test", EXTENSION)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)

    calls: list[tuple[str, dict[str, Any], dict[str, Any]]] = []

    def run_subcommand(name: str, payload: dict[str, Any], **options: Any):
        calls.append((name, payload, options))
        if error is not None:
            raise error
        return response

    ctx = Hooks()
    core = SimpleNamespace(
        payload=lambda event, kwargs: {
            "hook_event_name": event,
            "tool_name": kwargs.get("tool_name"),
            "tool_input": kwargs.get("args"),
            "cwd": "/work",
        },
        run_subcommand=run_subcommand,
        HookFailure=RuntimeError,
    )
    module.register(ctx, core)
    return ctx.callbacks["pre_tool_call"], calls


def set_profile(monkeypatch: pytest.MonkeyPatch, profile: str) -> None:
    monkeypatch.delenv("HERMES_HOME", raising=False)
    monkeypatch.delenv("HERMES_PROFILE_NAME", raising=False)
    monkeypatch.setenv("HERMES_PROFILE", profile)


def test_modify_response_is_passed_to_hermes(monkeypatch: pytest.MonkeyPatch) -> None:
    set_profile(monkeypatch, "default")
    args = {"command": "git push --force-with-lease=a:b"}
    hook, calls = load_hook({"action": "modify", "args": args})

    result = hook(tool_name="terminal", args={"command": "git push"})

    assert result == {"action": "modify", "args": args}
    assert calls[0][0] == "push-rebase"
    assert calls[0][1]["profile"] == "default"
    assert calls[0][2]["strict"] is True


def test_block_response_is_passed_to_hermes(monkeypatch: pytest.MonkeyPatch) -> None:
    set_profile(monkeypatch, "default")
    hook, _ = load_hook({"action": "block", "message": "conflict"})

    assert hook(tool_name="terminal", args={"command": "git push"}) == {
        "action": "block",
        "message": "conflict",
    }


def test_empty_response_allows(monkeypatch: pytest.MonkeyPatch) -> None:
    set_profile(monkeypatch, "default")
    hook, _ = load_hook({})

    assert hook(tool_name="terminal", args={"command": "git push"}) is None


def test_non_push_commands_and_other_tools_skip_the_subcommand(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    set_profile(monkeypatch, "default")
    hook, calls = load_hook({})

    assert hook(tool_name="terminal", args={"command": "git status"}) is None
    assert hook(tool_name="browser", args={"command": "git push"}) is None
    assert calls == []


def test_other_profiles_are_not_touched(monkeypatch: pytest.MonkeyPatch) -> None:
    set_profile(monkeypatch, "research")
    hook, calls = load_hook({"action": "block", "message": "x"})

    assert hook(tool_name="terminal", args={"command": "git push"}) is None
    assert calls == []


@pytest.mark.parametrize("response", [None, {"action": "other"}, {"action": "modify"}])
def test_unusable_responses_fail_closed(
    monkeypatch: pytest.MonkeyPatch, response: Any
) -> None:
    set_profile(monkeypatch, "default")
    hook, _ = load_hook(response)

    result = hook(tool_name="terminal", args={"command": "git push"})

    assert result is not None and result["action"] == "block"


def test_subcommand_failure_fails_closed(monkeypatch: pytest.MonkeyPatch) -> None:
    set_profile(monkeypatch, "default")
    hook, _ = load_hook(error=RuntimeError("timeout"))

    result = hook(tool_name="terminal", args={"command": "git push"})

    assert result is not None and result["action"] == "block"
    assert "timeout" in result["message"]
