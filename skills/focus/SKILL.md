---
name: focus
description: Use when picking a work focus (inspect / implement / verify / answer) from a human's utterance with `foundation focus`; returns one focus or sends it back to the human.
---

# focus

`foundation focus` は、直前の AI 発言と人間の最後の発話を `foundation decide` と同じ provider に渡し、作業の向きを4つの候補から選ぶ。
候補は host が持つ。`foundation decide` は選ぶだけで、選べないときは人間へ戻す。
provider と認証は `skills/intake-hint/SKILL.md` と同じ規則に従う（`FOUNDATION_DECIDE_PROVIDER`）。

結果は助言である。承認やツールの制御には使わない。
閾値は `intake-hint` の値を仮に流用していて、実測していない。

## 必要条件

- `foundation` のバイナリが別途インストール済みであること。
- このスキルはバイナリをインストールせず、設定やファイルを変更しない。

## 使い方

入力は `foundation intake-hint` と同じ。標準入力に JSON を1つ渡す。

```sh
echo '{"previous_ai_message": null, "user_message": "この設定ファイルが何をしているか読んで教えて"}' \
  | foundation focus [--dry-run] [--timeout <seconds>]
```

## 候補

- `inspect`: 変更せずに読む、調べる、確認する。
- `implement`: コードや設定やファイルを変える。
- `verify`: テストや実機で、目的を満たすかを確かめる。
- `answer`: 作業を伴わず、会話で答える。

## 出力

候補が1つだけ明確に当てはまるとき。

```json
{"route":"hint","focus":"inspect","probabilities":{"inspect":0.92,"implement":0.05,"verify":0.1,"answer":0.03}}
```

次のときは `focus` を返さず、人間へ戻す。

```json
{"route":"human","reason":"low_confidence","probabilities":{"...":0.5}}
```

- `low_confidence`: 確率が 0.35 以上 0.65 以下の候補がある、どれも当てはまらない、または複数が当てはまる。
- `undecidable`: provider の失敗、JSON でない応答、質問の欠け、範囲外の確率。`probabilities` は付かない。

人間へ戻されたら、確認が済むまで自分で focus を決めて作業を進めない。

## Hermes の自動助言

自動判定は初期状態で無効であり、有効化するときは `<HERMES_HOME>/plugin-data/foundation/focus.enabled` を作成する。
例: `mkdir -p "$HERMES_HOME/plugin-data/foundation" && touch "$HERMES_HOME/plugin-data/foundation/focus.enabled"`。
無効化するときは同ファイルを削除する。
有効な場合、Hermes の `pre_llm_call` でユーザー発話ごとに同期実行し、結果を次の推論へ助言として注入する。
入力は現在の `user_message` と、履歴に存在する直近の通常 assistant 発言だけで、会話履歴全体は送らない。
直近発言のない場合は `previous_ai_message: null` を渡す。
「通常発言」は assistant ロールで tool_calls がなく、空でない文字列 content を持つ履歴項目とする。
会話内容は `foundation decide` の既存設定に従う先へ送られ得る。
hook は内容を保存・ログ出力せず、独自の provider やモデルを指定しない。
実行 timeout は10秒で、失敗時はHermesのfail-openにより助言なしで継続する。
棄権と実行失敗は別の助言として示すが、いずれも作業を強制停止せず、意図が不明な場合の確認を促す。
