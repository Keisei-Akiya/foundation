---
name: property-based-testing
description: Use when writing property-based tests in this repo. Picks the tool per language.
---

# property-based-testing

値が動くテストは、example ではなく性質（property）で書く。

## ツール

- Rust は `proptest` を使う。dev-dependency に入れ、`Cargo.lock` も更新する。
- Python は `Hypothesis` を使う。Hermes 実物と組む pytest に使う。

## 使い分け

- 判定の純粋関数、redact、パーサーなど、値が動くものを性質にする。
- タイムアウト、接続拒否、認証ヘッダー、CLI 引数の誤りなど、状況が違うものは example のまま書く。
- 実プロセスを叩く性質は遅い。プロセスは1回だけ起動して使い回し、ケース数を 32〜64 に絞る。純粋関数は 1000 以上回してよい。
- 失敗時の seed は `proptest-regressions/` に残るので、コミットして再現に使う。

## 比較で選んだ理由

- `proptest` は Rust で採用が最も多く、制約つきの値を strategy で書け、縮約が強い。
- `Hypothesis` は Python で最も使われ、縮約と失敗例の保存が強い。
