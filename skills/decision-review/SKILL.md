---
name: decision-review
description: Review code with reusable decision-model questions; save full probabilities as JSON and print a compact summary.
---

# decision-review

差分と判断に必要なファイル本文を `foundation decide` に渡し、開発時の確認材料となる質問ごとの判断確率を得る。
結果は合否や正しさの証明ではない。
判断モデルの概念は `decision-model-knowledge`、CLI の仕様は `decide-cli` を参照する。

## 質問セット

`questions.json` の `dev` 質問セットは、言語に依存しない関数型設計の観点を確認する。
`fp-principles` の一部の原則を質問にしたものであり、関数型設計全体を網羅しない。
各質問は記載された命題を尋ねるため、命題が当てはまることだけで常に原則違反だとは限らない。

## 実行

1. 差分またはレビュー対象のコードを入力ファイルにまとめる。
   複数ファイル間の関係を見る場合は、関連本文も含める。
2. インストール済みスキルの `run.py` を実行する。
   `python3 -I "${HERMES_HOME:-$HOME/.hermes}/foundation/skills/decision-review/run.py" <input-file> [--out <json-file>]`
   `foundation` バイナリは `PATH` から解決し、`foundation decide --spec -` を呼ぶ。
   provider の選択は `foundation decide` の既定に任せる。
   `--out` を省略すると `${TMPDIR:-/tmp}` 配下に結果JSONを作る。
   標準出力の先頭行にJSONの絶対パスを表示し、続けて入力の絶対パスを一度だけ表示する。
3. 入力を40行ごとの連続した領域に分割して全領域を判定する。
   各領域の ID は入力ファイルの絶対パスと元の行範囲で作る。
   diff形式を入力した場合も行番号は入力ファイル上の位置であり、差分パーサーによるソース行番号ではない。
4. `dev` の各原則について、各領域ごとに独立した `predicate` と行位置 `choice` を渡す。
   `choice` には領域内の各行を元入力の絶対パスと行番号で示す。
   領域が2行以上なら実在する行だけを候補にし、2行未満の場合だけ `unknown` を含める。
   候補が選ばれたこと自体は問題の存在を意味しない。
5. スクリプトは全ての有効な predicate 確率と choice 候補ごとの確率を、足切りせず一つのJSONファイルに保存する。
   標準出力には各領域・原則の predicate 確率、選択行番号と元テキスト、確率上位3行を表示する。
   標準出力にもJSONが全候補確率を保持することを明記する。
   確率は確認の手掛かりであり、正しさや誤りを証明しない。
   成功時は標準出力の末尾に「次の手順」を表示する。
   原則別の確認内容は `questions.json` の各原則にある `next` の値である。
6. コマンドが非ゼロ終了した場合、不正な応答を受けた場合、質問への回答・候補ID・確率が欠けた場合は非ゼロ終了し、「未確認」と報告する。
   部分応答では有効な predicate 値をJSONと標準出力に残しつつ、欠落を明示して成功扱いしない。

## コード上の問題の位置を探す

コードレビューでは、問題が存在するかの判断と、問題がある場合の位置の選択を分ける。

1. 対象と文脈を分けて入力を作る。
   対象はレビューする差分、関数、またはコード片とし、文脈には関連する呼び出し元・型・仕様など判断に必要な本文だけを含める。
   文脈だけの箇所を問題候補として扱わない。
2. `run.py` は入力ファイルを40行ずつの連続領域に分け、各領域にパスと行範囲から決まる ID を付ける。
   関数や hunk の境界は解析しないため、必要な比較対象や周辺文脈は入力ファイルに含める。
3. 各原則について問題の有無を `predicate` で独立に尋ね、次にその原則に最も当てはまる行を `choice` で一つ選ばせる。
   領域が2行以上なら確率が低くても実在する行を一つ選び、問題の有無は別の `predicate` 回答で示す。
   2行未満の領域に限り、該当行を特定できない、または該当箇所がない場合の選択肢として `unknown` を含める。
   Choice は領域ごとに実行されるため、選択位置が確定的な問題位置とは限らない。
4. 問題の有無、選択した候補行の元テキスト、上位3行を標準出力で確認し、全候補の確率はJSONで確認する。
   確率と選択位置はレビューの手掛かりであり、問題の証明や確定した指摘として扱わない。

実装では各領域に対して `dev` 質問セットの各 predicate と location choice を送る。
領域 ID は入力ファイルの絶対パスと40行単位の元の行範囲から作る。
行候補 ID は同じ絶対パスと元入力の個別行番号から作る。
入力が空ならレビューを送らず、空入力を明示して正常終了する。
4 MiB を超える spec は送信せず、未確認として報告する。
現在の単位は入力ファイルの連続領域であり、関数境界や diff hunk の解析はしない。
差分を入力した場合の位置は差分テキスト内の行であり、ソースの行番号とは限らない。

この使い分けは、TypeSafe の semantic-find 例が、行 ID の Choice による順位付けと独立した Noul による存在判断を分け、Choice が必ず候補を順位付けするため存在判断が必要だと説明している点に基づく。
Jev code-review の例も、差分の行を候補として扱い、verdict と where を別の質問にしている。
いずれも確率は確認先を示すもので、コード上の事実を確定するものではない。

参考:
- TypeSafe, “Line-by-line search”: https://docs.typesafe.ai/cookbooks/semantic_find
- Jev code-review, `src/jev/questions.ts`: https://github.com/itsoltech/jev-code-review/blob/main/src/jev/questions.ts

判断結果だけを根拠に commit や push を止めない。
