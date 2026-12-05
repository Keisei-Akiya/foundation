from __future__ import annotations

import importlib.util
import shutil
import sys
import types
from pathlib import Path

from hermes_runtime import BINARY_PATH, IsolatedHermesHome, invoke_hook, registered_hooks
from hermes_cli.plugins import _reset_plugin_managers_for_tests


ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
EXTENSION_PATH = ROOT / "adapters/hermes/plugin/hooks_ext/focus_hook.py"
BUILT_BINARY = ROOT / "target/debug/foundation"


def _extension():
    spec = importlib.util.spec_from_file_location("focus_extension_test", EXTENSION_PATH)
    if spec is None or spec.loader is None:
        raise AssertionError("could not load focus extension")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class FakeCore:
    def __init__(self, result=None, error=None):
        self.result = result
        self.error = error
        self.calls = []

    def focus_enabled(self):
        return True

    def run_subcommand(self, name, payload, **kwargs):
        self.calls.append((name, payload, kwargs))
        if self.error:
            raise self.error
        return self.result

    class Logger:
        @staticmethod
        def warning(*_args):
            return None

    logger = Logger()


def test_four_choices_are_injected_as_advice():
    extension = _extension()
    for choice in ("inspect", "implement", "verify", "answer"):
        core = FakeCore({"route": "hint", "focus": choice})
        result = extension.on_pre_llm_call(core, user_message="synthetic request")
        assert choice in result["context"]
        assert "advisory only" in result["context"]


def test_abstention_failure_invalid_result_and_timeout_are_distinguished():
    extension = _extension()
    abstained = extension.on_pre_llm_call(FakeCore({"route": "human"}), user_message="synthetic ambiguous")
    assert "abstained" in abstained["context"]
    core = FakeCore(error=TimeoutError("synthetic timeout"))
    assert extension.on_pre_llm_call(core, user_message="synthetic request") is None
    assert core.calls[0][2] == {"strict": True, "timeout": 10}
    invalid = extension.on_pre_llm_call(FakeCore({"route": "hint", "focus": "other"}), user_message="synthetic request")
    assert "failed" in invalid["context"]


def test_current_user_turn_bounds_previous_ai_message_and_tool_loop():
    extension = _extension()
    history = [
        {"role": "assistant", "content": "synthetic earlier"},
        {"role": "user", "content": "synthetic same"},
        {"role": "assistant", "content": "synthetic answer"},
        {"role": "user", "content": "synthetic same"},
        {"role": "assistant", "tool_calls": [{"id": "call"}], "content": "tool loop"},
        {"role": "tool", "content": "tool output"},
    ]
    core = FakeCore({"route": "hint", "focus": "inspect"})
    extension.on_pre_llm_call(
        core, user_message="synthetic same", conversation_history=history
    )
    assert core.calls[0][1] == {
        "user_message": "synthetic same",
        "previous_ai_message": "synthetic answer",
    }


def test_tool_loop_without_prior_normal_assistant_has_no_previous_message():
    extension = _extension()
    core = FakeCore({"route": "hint", "focus": "verify"})
    history = [
        {"role": "user", "content": "synthetic current"},
        {"role": "assistant", "tool_calls": [{"id": "call"}], "content": "tool loop"},
        {"role": "tool", "content": "tool output"},
    ]
    extension.on_pre_llm_call(
        core, user_message="synthetic current", conversation_history=history
    )
    assert core.calls[0][1]["previous_ai_message"] is None


def test_disabled_by_default_and_runs_through_real_hermes_dispatch(monkeypatch):
    binary = BINARY_PATH if BINARY_PATH.is_file() else BUILT_BINARY
    assert binary.is_file(), "build foundation before running this suite"
    assert "pre_llm_call" in registered_hooks()
    with IsolatedHermesHome(enable_foundation=True) as runtime:
        shutil.copy2(binary, runtime.bin / "foundation")
        (runtime.home / "plugin-data/foundation").mkdir(parents=True)
        import hermes_cli.plugins as hermes_plugins
        _reset_plugin_managers_for_tests()
        manager = hermes_plugins.PluginManager()
        monkeypatch.setattr(hermes_plugins, "_delivery_manager", lambda: manager)
        results = invoke_hook("pre_llm_call", user_message="synthetic disabled")
        assert not any("focus" in str(result) for result in results)

        (runtime.home / "plugin-data/foundation/focus.enabled").touch()
        core = FakeCore({"route": "hint", "focus": "verify"})
        import adapters.hermes.plugin as plugin
        monkeypatch.setattr(plugin, "_core", lambda: core)
        monkeypatch.setattr(plugin, "resolve_binary", lambda: str(runtime.bin / "foundation"))
        monkeypatch.setattr(plugin, "_hermes_home", lambda: runtime.home)
        # Load the real plugin into the isolated manager with opt-in enabled.
        manager.unload()
        _reset_plugin_managers_for_tests()
        manager = hermes_plugins.PluginManager()
        monkeypatch.setattr(hermes_plugins, "_delivery_manager", lambda: manager)
        from hermes_cli.plugins_context import PluginContext
        from hermes_cli.plugins_manifest import PluginManifest
        ctx = PluginContext(PluginManifest(name="foundation", source="user"), manager)
        plugin.register(ctx)
        assert "pre_llm_call" in manager._hooks
        focus_callbacks = [
            callback for callback in manager._hooks["pre_llm_call"]
            if getattr(callback, "__name__", "") == "on_pre_llm_call"
        ]
        assert len(focus_callbacks) == 1
        results = invoke_hook(
            "pre_llm_call",
            user_message="synthetic: verify changes",
            conversation_history=[
                {"role": "user", "content": "synthetic earlier question"},
                {"role": "assistant", "content": "synthetic: previous normal text"},
                {"role": "user", "content": "synthetic: normalized historical user"},
                {"role": "assistant", "tool_calls": [{"id": "call"}], "content": "ignored tool turn"},
                {"role": "tool", "content": "ignored output"},
            ],
        )
        assert len(core.calls) == 1
        name, payload, options = core.calls[0]
        assert name == "focus"
        assert payload == {
            "user_message": "synthetic: verify changes",
            "previous_ai_message": "synthetic: previous normal text",
        }
        assert options == {"strict": True, "timeout": 10}
        assert any("verify" in result.get("context", "") for result in results if isinstance(result, dict))
