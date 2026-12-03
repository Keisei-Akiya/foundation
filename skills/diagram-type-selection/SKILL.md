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

## 追加確認フォーム

意図の確認をフォームで行う場合は、図型選択とは別の手段として CLI でフォームを作る。ID は会話内で一意な短い名前にし、回答を後で対応づけられる安定した項目 ID を付ける。

```sh
foundation diagram form create <id> --title '確認したいこと'
foundation diagram form add <id> --item-id goal --kind free-text --label '望む結果は何ですか？'
foundation diagram form add <id> --item-id priority --kind single-choice --label '最優先事項は？' speed=速度 quality=品質
foundation diagram form render <id>
```

`add` の kind は `free-text`、`yes-no`、`single-choice`、`multiple-choice`。選択式は `option-id=表示ラベル` を渡す。CLI が検証したフォームを `render` で確認してから、ユーザーに「`/foundation-diagram <id>` を実行して回答してください」と案内する。ウィジェットは CLI が保存した同じフォームを開いて回答を保存するが、エージェントが自動でウィジェットを開くことも、回答を会話へ自動で返すこともない。ユーザーが回答完了を伝えた後、エージェントが結果を読み、会話を続ける。

```sh
foundation diagram form status <id>
foundation diagram form read <id>
```

`status` は有効な回答が一つ以上あれば `answered` を返し、全項目の回答完了は意味しない。`read` の JSON の回答 ID をフォームの項目 ID と照合し、未回答項目を特定する。引数なしの `/foundation-diagram` 一覧には回答が一件もないフォームだけが表示されるため、途中まで回答済みのフォームは一覧に出ない。途中回答を続けるときは `/foundation-diagram <id>` で直接開き、保存済み回答を読み戻して未回答項目だけを続ける。ユーザーが完了を伝えたときも、未回答があれば必要に応じてその項目だけを質問し、回答済み項目を再度尋ねない。`unanswered` は有効な回答がない状態であり、`corrupt` は結果を使わずユーザーに知らせる。結果を読まずに回答を推測せず、回答を捏造したりユーザーになりすましたりしない。`foundation diagram form answer` は CLI テスト専用ではなく、ユーザーが明示した回答を記録するサポート済みの実行時書き込みでもある。回答入力は通常ウィジェットに任せ、CLI で記録する場合もユーザーが実際に示した回答だけを渡す。

## ツリーのレビュー回答

ツリーを作成して `render` で確認した後、ユーザーに「`/foundation-diagram <id>` を実行して各節点をレビューしてください」と案内する。ウィジェットはその ID のツリーを開いてレビュー印を保存する。引数なしの `/foundation-diagram` は回答待ちの図を一覧表示する。

```sh
foundation diagram tree rows <id>
foundation diagram tree review-status <id>
foundation diagram tree review-read <id>
```

`rows` の節点 ID と `review-read` の `marks` キーを照合する。`review-status` の `answered` は少なくとも一つ有効なレビュー印があることだけを示し、全節点の回答完了を示さない。未回答の節点があれば必要に応じてユーザーに尋ね、回答を作ったりユーザーの代わりにレビュー印を付けたりしない。`review-status` の `unanswered` はレビュー結果がない状態で、終了コード 3。`corrupt` は結果を使わずユーザーに知らせる。`review-read` は現在の節点に一致する印を `marks` に返し、ツリーから削除済みなど現在存在しない ID の印を `stale` に分けて返す。`stale` の印は現在のレビューとして扱わない。
