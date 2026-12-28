from __future__ import annotations

from typing import Any


HINT = "人への返答は図やツリーを中心に示す。図を描く前に diagram-messaging スキルを読み、構造のない一行の事実だけなら短いテキストで答える。"


def register(ctx: Any, core: Any) -> None:
    def on_pre_llm_call(**kwargs: Any) -> dict[str, str] | None:
        if kwargs.get("parent_session_id") or kwargs.get("platform") == "subagent":
            return None
        return {"context": HINT}

    ctx.register_hook("pre_llm_call", on_pre_llm_call)
