---
name: diagram-type-selection
description: Use when deciding whether a request should become a supported diagram.
---

# diagram-type-selection

このスキルは、依頼を図にする価値があるか、現行の図型で表現できるかを判断し、対応できる場合に型選択の結果を内容充填と CLI 描画へ渡す。
型選択の有効性を示す計測結果は扱わない。

## 選択手順

依頼文と直前の AI 発言を含むテキストを request-file に書き、1段階目を実行する。
コマンド形式は `python3 -I skills/diagram-type-selection/spec.py category <request-file>` で spec を作り、`foundation decide --spec <spec-file>` で判断し、同じスクリプトの `resolve category <result.json>` で結果を検証する。
`resolve` が `none` を返した場合は通常のテキスト応答を続ける。

大分類が `none` でなければ、その値を使って `python3 -I skills/diagram-type-selection/spec.py type <category> <request-file>` を実行する。
出力が `none` の場合は判断を呼ばずに通常のテキスト応答を続ける。
それ以外は再び `foundation decide --spec <spec-file>` を実行し、`resolve type <result.json>` で検証する。
ここでも `none` なら図を作らない。

判断モデルが使えない場合、応答や結果ファイルが不正な場合、または実装済みの型がない場合は、図を作らず通常のテキスト応答を続ける。
選択肢と実装済み型の対応は `questions.json` を正本とし、型を追加するときはこの設定だけを更新する。

## 型選択後

`tree` が選ばれた場合は、依頼文からタイトルと節点を作り、節点ごとに安定した ID と親 ID を与える。
`foundation diagram tree create` と `add` で図を構築し、`render` で検証する。
入力形式と制約は `foundation diagram tree` のヘルプと CLI テストを正本とし、CLI が失敗した場合は通常のテキスト応答を返す。
