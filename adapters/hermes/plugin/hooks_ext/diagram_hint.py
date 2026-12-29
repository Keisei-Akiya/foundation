from __future__ import annotations

from typing import Any


HINT = "人への返答は図やツリーを中心に示す。図を描く前に diagram-messaging スキルを読み、構造のない一行の事実だけなら短いテキストで答える。"
APP_HINT = (
    "図の形式: 返答は短い本文と図のコードブロックに分ける。本文は結論を先に1〜3文の自然な文章で書く。"
    "図は本文を繰り返さず構造を示し、構造のない一行の事実には付けない。::preview、SVG、HTML は書かない。"
    "階層や分解は ```tree。中身は半角空白2つで段を下げる '- ' の箇条書きで、1行に1項目。最上位を複数行にすると木が横に並ぶ。"
    "手順や分岐は ```flow。中身は1行に矢印1本で 'A -> B' か 'A -> B : 条件'。同じ文言は同じ箱になる。"
)
APP_PLATFORMS = frozenset({"desktop"})


def register(ctx: Any, core: Any) -> None:
    def on_pre_llm_call(**kwargs: Any) -> dict[str, str] | None:
        if kwargs.get("parent_session_id") or kwargs.get("platform") == "subagent":
            return None
        return {"context": APP_HINT if kwargs.get("platform") in APP_PLATFORMS else HINT}

    def on_transform_llm_output(**kwargs: Any) -> str | None:
        response = kwargs.get("response_text")
        if kwargs.get("platform") not in APP_PLATFORMS or not response or "```" not in response:
            return None
        result = core.run_subcommand("reply-diagrams", {"response_text": response})
        return (result or {}).get("text") or None

    ctx.register_hook("pre_llm_call", on_pre_llm_call)
    ctx.register_hook("transform_llm_output", on_transform_llm_output)
