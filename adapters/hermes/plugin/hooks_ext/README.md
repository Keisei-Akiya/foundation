# hooks_ext

1 hook 1 ファイルで置く。`_` で始まるファイルと `.md` は読み込まれない。
各ファイルは `register(ctx, core)` を持つ。
`core.run_subcommand(name, payload, strict=False, timeout=5)` は `foundation <name>` を呼ぶ。
`core.payload(event, kwargs)` は shell hook と同じ stdin JSON を作る。
`core.hermes_home()` は `HERMES_HOME` を返す。
読み込みに失敗した拡張はログに残して読み飛ばす。他の hook は止まらない。

## Diagram hint

`diagram_hint.py` はアプリの会話で `transform_llm_output` も登録し、返信の `tree` と `flow` のコードブロックを `foundation reply-diagrams` で図に置き換える。

`diagram_hint.py` は `pre_llm_call` に静的な案内を加え、人への返答を図中心にする。
親セッションがある呼び出しと subagent では案内を加えない。

## Focus advice

`focus_hook.py` は Hermes の `pre_llm_call` に登録される opt-in hook であり、Hermes が渡す `conversation_history` から直近の user message と通常の assistant reply を取得して `foundation focus` に渡す。
assistant の tool-call message は prior reply として使わない。
有効化する場合は `<HERMES_HOME>/plugin-data/foundation/focus.enabled` を作る。
hook は分類結果を助言 context として付与するだけで、実行スキルではなくツールを制御しない。
通信・分類失敗時は通常の Hermes 処理を継続する。
