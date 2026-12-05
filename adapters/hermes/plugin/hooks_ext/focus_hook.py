"""Opt-in pre-LLM focus advice using the existing focus CLI."""
from __future__ import annotations

from typing import Any


_CATEGORIES = frozenset({"inspect", "implement", "verify", "answer"})
_TIMEOUT_SECONDS = 10


def _previous_ai_message(history: Any, user_message: str) -> str | None:
    if not isinstance(history, list):
        return None
    user_index = next(
        (
            index
            for index in range(len(history) - 1, -1, -1)
            if isinstance(history[index], dict)
            and history[index].get("role") == "user"
            and history[index].get("content") == user_message
        ),
        None,
    )
    if user_index is None:
        return None
    for message in reversed(history[:user_index]):
        if not isinstance(message, dict) or message.get("role") != "assistant":
            continue
        if message.get("tool_calls"):
            continue
        content = message.get("content")
        if isinstance(content, str) and content.strip():
            return content
    return None


def _advice(result: Any) -> str:
    if isinstance(result, dict) and result.get("route") == "hint" and result.get("focus") in _CATEGORIES:
        return (
            f"Focus classifier suggests {result['focus']}. This is advisory only; "
            "follow the user's explicit request and do not treat the label as approval or a tool restriction."
        )
    if isinstance(result, dict) and result.get("route") == "human":
        return (
            "Focus could not be determined (classifier abstained). If the user's intent is unclear, "
            "ask before proceeding; do not infer a focus from this result."
        )
    return (
        "Focus classification failed or returned an invalid result. If the user's intent is unclear, "
        "ask before proceeding; do not infer a focus from this result."
    )


def on_pre_llm_call(core: Any, **kwargs: Any) -> dict[str, str] | None:
    user_message = kwargs.get("user_message")
    if not isinstance(user_message, str) or not user_message.strip():
        prompt = kwargs.get("prompt")
        user_message = prompt if isinstance(prompt, str) else None
    if not isinstance(user_message, str) or not user_message.strip():
        return None

    payload = {
        "user_message": user_message,
        "previous_ai_message": _previous_ai_message(
            kwargs.get("conversation_history"), user_message
        ),
    }
    try:
        result = core.run_subcommand(
            "focus", payload, strict=True, timeout=_TIMEOUT_SECONDS
        )
        context = _advice(result)
    except Exception as error:  # noqa: BLE001 - advisory hook must fail open
        core.logger.warning("foundation focus failed; continuing without focus advice: %s", error)
        return None
    return {"context": context}


def register(ctx: Any, core: Any) -> None:
    if not core.focus_enabled():
        return
    ctx.register_hook("pre_llm_call", lambda **kwargs: on_pre_llm_call(core, **kwargs))
