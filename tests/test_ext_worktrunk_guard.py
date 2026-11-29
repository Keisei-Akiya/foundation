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
    / "adapters/hermes/plugin/hooks_ext/worktrunk_guard.py"
)


class Hooks:
    def __init__(self) -> None:
        self.callbacks: dict[str, Any] = {}

    def register_hook(self, event: str, callback: Any) -> None:
        self.callbacks[event] = callback


def load_guard(response: Any = None, error: Exception | None = None):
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

    spec = importlib.util.spec_from_file_location("worktrunk_guard_test", EXTENSION)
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


def test_worktrunk_guard_blocks_subcommand_block_response(monkeypatch: pytest.MonkeyPatch) -> None:
    set_profile(monkeypatch, "default")
    hook, calls = load_guard({"action": "block", "message": "use wt"})

    result = hook(tool_name="terminal", args={"command": "git worktree add ../new"})

    assert result == {"action": "block", "message": "use wt"}
    assert calls[0][0] == "worktrunk-guard"
    assert calls[0][1]["profile"] == "default"
    assert calls[0][2] == {"strict": True, "timeout": 5}


def test_worktrunk_guard_allows_empty_object_for_default_profile(monkeypatch: pytest.MonkeyPatch) -> None:
    set_profile(monkeypatch, "default")
    hook, calls = load_guard({})

    result = hook(tool_name="terminal", args={"command": "git status"})

    assert result is None
    assert len(calls) == 1


@pytest.mark.parametrize("failure", ["missing binary", "crash", "timeout"])
def test_worktrunk_guard_fails_closed_on_subcommand_error(
    monkeypatch: pytest.MonkeyPatch, failure: str
) -> None:
    set_profile(monkeypatch, "default")
    hook, _ = load_guard(error=RuntimeError(failure))

    result = hook(tool_name="terminal", args={"command": "git status"})

    assert result is not None
    assert result["action"] == "block"
    assert failure in result["message"]


@pytest.mark.parametrize("response", [None, {"action": "allow"}, {"unexpected": True}])
def test_worktrunk_guard_fails_closed_on_invalid_response(
    monkeypatch: pytest.MonkeyPatch, response: Any
) -> None:
    set_profile(monkeypatch, "default")
    hook, _ = load_guard(response)

    result = hook(tool_name="terminal", args={"command": "git status"})

    assert result is not None
    assert result["action"] == "block"
    assert "blocked" in result["message"]


def test_worktrunk_guard_uses_active_profile_when_payload_omits_profile(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    set_profile(monkeypatch, "reviewer")
    hook, calls = load_guard({})

    result = hook(tool_name="terminal", args={"command": "git worktree add ../new"})

    assert result is None
    assert calls == []


def test_worktrunk_guard_uses_launcher_profile_when_payload_omits_profile(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    set_profile(monkeypatch, "default")
    monkeypatch.setenv("HERMES_PROFILE_NAME", "reviewer")
    hook, calls = load_guard({})

    result = hook(tool_name="terminal", args={"command": "git worktree add ../new"})

    assert result is None
    assert calls == []


@pytest.mark.parametrize("tool_name", ["write_file", "bash", "Bash"])
def test_worktrunk_guard_ignores_non_terminal_tools(
    monkeypatch: pytest.MonkeyPatch, tool_name: str
) -> None:
    set_profile(monkeypatch, "default")
    hook, calls = load_guard({"action": "block", "message": "blocked"})

    assert hook(tool_name=tool_name, args={"command": "git worktree add ../new"}) is None
    assert calls == []


def test_registered_extension_calls_real_foundation_binary(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import sys
    import types

    from hermes_runtime import BINARY_PATH

    assert BINARY_PATH.is_file(), "build foundation before running this test"
    monkeypatch.setenv("FOUNDATION_BIN", str(BINARY_PATH))
    monkeypatch.setenv("HERMES_PROFILE", "default")
    monkeypatch.delenv("HERMES_PROFILE_NAME", raising=False)
    profiles = types.ModuleType("hermes_cli.profiles")
    setattr(profiles, "current_profile_name", lambda default="default": default)
    hermes_cli = types.ModuleType("hermes_cli")
    hermes_cli.__path__ = []
    monkeypatch.setitem(sys.modules, "hermes_cli", hermes_cli)
    monkeypatch.setitem(sys.modules, "hermes_cli.profiles", profiles)

    plugin_spec = importlib.util.spec_from_file_location(
        "foundation_plugin_test", EXTENSION.parents[1] / "__init__.py"
    )
    assert plugin_spec is not None and plugin_spec.loader is not None
    plugin = importlib.util.module_from_spec(plugin_spec)
    plugin_spec.loader.exec_module(plugin)

    class PluginHooks:
        def __init__(self) -> None:
            self.callbacks: dict[str, list[Any]] = {}

        def register_hook(self, event: str, callback: Any) -> None:
            self.callbacks.setdefault(event, []).append(callback)

    ctx = PluginHooks()
    plugin.register(ctx)
    results = [
        callback(tool_name="terminal", args={"command": "git worktree add ../new"})
        for callback in ctx.callbacks["pre_tool_call"]
    ]

    assert any(
        isinstance(result, dict) and result.get("action") == "block" for result in results
    )
