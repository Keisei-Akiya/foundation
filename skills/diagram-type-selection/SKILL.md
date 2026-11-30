---
name: diagram-type-selection
description: Use when deciding whether a request should become a supported diagram.
---

# diagram-type-selection

このスキルは、依頼を図にする価値があるか、現行の図型で表現できるかを判断し、対応できる場合に型選択の結果を内容充填と CLI 描画へ渡す。
型選択の有効性を示す計測結果は扱わない。

## 選択手順

依頼文と直前の AI 発言を使い、次の2段階で判断する。
1段階目の結果を受け取ってから2段階目を実行する。
`foundation decide` の Choice spec は `decide-cli` スキルの形式に従い、例の `...` は実際の発話で置き換える。

### 1段階目: 大分類

現在の依頼文が、会話だけより図で扱うと有用かを判断する。
直前の AI 発言が利用者に判断・選択・確認を求めた内容かも入力に含める。

| 値 | 意味 |
| --- | --- |
| `flow` | 手順、状態遷移、分岐を順に追う |
| `contrast` | 複数案や対象の違いを並べて見る |
| `hierarchy` | 親子関係や理由を階層で整理する |
| `data` | 数値、時系列、分布、尺度を視覚化する |
| `choice` | 選択肢、確認項目、判断結果を扱う |
| `none` | 図にする必要がない、依頼が不明確、または図にする根拠が足りない |

直前の AI 発言が利用者に判断を求めたという情報だけで、図を選ばない。
現在の依頼自体に、図で扱う具体的な対象がある場合に限って次へ進む。

```json
{
  "input": {"request": "...", "previous_ai_message": "..."},
  "questions": [{
    "name": "category",
    "type": "choice",
    "instructions": "依頼文と直前のAI発言から、図で扱う対象の大分類を1つ選ぶ。図にする必要がない、または情報が足りなければ none を選ぶ。",
    "choices": [
      {"value": "flow", "description": "手順、状態遷移、分岐"},
      {"value": "contrast", "description": "複数案や対象の違い"},
      {"value": "hierarchy", "description": "親子関係や理由の階層"},
      {"value": "data", "description": "数値、時系列、分布、尺度"},
      {"value": "choice", "description": "選択肢、確認項目、判断結果"},
      {"value": "none", "description": "図が不要、情報不足、根拠不足"}
    ]
  }]
}
```

### 2段階目: 対応する図型

大分類と依頼文を使い、その分類に属する実装済みの型だけから選ぶ。
現行の `foundation diagram` CLI が作成・描画できるのは `hierarchy` 分類の `tree` 型だけである。

| 大分類 | 現行の候補 |
| --- | --- |
| `hierarchy` | `tree` |
| `flow`、`contrast`、`data`、`choice` | `none` |

大分類が `none` なら2段階目を実行しない。
分類に対応する実装済み型がない、依頼が曖昧、または型で表すと意味が損なわれる場合は `none` を選ぶ。
他の型を追加したときは、この表と2段階目の選択肢を同じ変更で更新する。

現行の `hierarchy` 候補に対する2段階目の spec は次の形にする。
1段階目の値を入力に含め、`tree` が内容を保てる場合だけ選ぶ。

```json
{
  "input": {"request": "...", "category": "hierarchy"},
  "questions": [{
    "name": "diagram_type",
    "type": "choice",
    "instructions": "hierarchy 分類の依頼を、実装済みの図型で表せるか判断する。適合しなければ none を選ぶ。",
    "choices": [
      {"value": "tree", "description": "親子関係や理由を階層で表すロジックツリー"},
      {"value": "none", "description": "tree では意味を保てない、または情報不足"}
    ]
  }]
}
```

## none と失敗時の扱い

次の場合は `none` として通常のテキスト応答を続け、図の作成や描画を試みない。

- いずれかの判断結果が `none` である。
- 判断モデルが呼び出せない、応答が不正、必要な値が欠けている。
- 選ばれた型が実装済みの候補に含まれない。

確率だけで `none` を別の型に置き換えない。
判断の失敗を、対応型を選んだことにして隠さない。

## 型選択後

`tree` が選ばれた場合は、汎用 LLM が依頼文からタイトルと節点を作り、節点ごとに安定した ID と親 ID を与える。
その後、`foundation diagram tree create` と `add` で図を構築し、`render` で検証済みのテキストを得る。
CLI の入力形式、制約、エラーは `foundation diagram tree` のヘルプと既存の CLI テストを正本とし、生成内容をそのまま信用しない。
CLI が失敗した場合はエラーに従って修正するか、図を作れない旨を通常のテキストで返す。

この手順は選択・内容充填・描画を人が順に実行するための基準であり、Hermes の会話から判断モデル、汎用 LLM、CLI が自動連携することを保証しない。
自動連携と型選択の有効性は、実機手順と実測を別途確認する。
