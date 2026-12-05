# focus 評価

このディレクトリには、focus の合成ラベル評価セットと実行スクリプトを置く。
利用者の実会話や非公開データは含めず、追加データも `source: synthetic` に限定する。
focus は Hermes の `pre_llm_call` hook が自動実行する内部分類 CLI であり、エージェント向け実行スキルではない。

## 実行

```sh
python3 tools/focus-eval/eval.py
python3 tools/focus-eval/eval.py --dry-run
python3 tools/focus-eval/eval.py --run --results "tools/focus-eval/results-$(date -u +%Y%m%dT%H%M%SZ).json"
```

まず通常実行でデータ形式を検査し、次に `--dry-run` で全件について focus の質問と `foundation decide` の送信先・model・本文を確認する。
`--dry-run` は外部送信しない。
内容を確認した後に限り `--run` を実行し、現在の `foundation decide` 設定と既定で合成データを送る。
provider/modelをスクリプトの引数で指定しない。
通信・応答の失敗時は迂回しない。

実行結果は既定で `results.json` に保存する。
ただし `--run` は既存の結果ファイルを上書きせず、指定先が存在する場合は実行を拒否する。
再実行では、例のように既存ファイルと重ならない `--results` を指定する。
`correct`、`wrong_selection`、正解がhumanのときの`abstain`、想定外棄権の`unexpected_abstain`、失敗の`error`を分ける。
focus CLI は通信エラーと一部の応答不正を `reason: undecidable` にまとめるため、この評価でもその区別はできない。
`low_confidence` は棄権であり、誤選択として数えない。

合成データは各候補と短い承諾を各1件、複数意図2件、曖昧発話2件の計12件で構成する。
この小規模で意図的に均衡させたセットは本番の分布を表さず、閾値や一般性能を確定する根拠にはならない。
