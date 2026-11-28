# skills

スキルに関するファイルを配置する。
これは `foundation` プラグインの構成要素であり、独立した製品ではない。

## 判断モデル

- `decision-model-knowledge/`: 判断モデル、Jev、質問と回答の型の概念。
- `decide-cli/`: `foundation decide` の使い方。

## 検索

- `wiki-search/`: `foundation wiki-search` の使い方。バイナリは別途インストールして利用する。

## レビューと入口の補助

- `review-hint/`: 過去のレビュー指摘（文書の固定値・重複、テストの独自クラス）を Jev で事前に検出する手順と計測結果。
- `intake-hint/`: `foundation intake-hint` の使い方と、人間へ戻す扱い、計測結果。

## Git と Worktrunk

- `git-worktrunk-policy/`: Hermesでのブランチ・worktree作成方針と、best-effortなterminal guardの範囲、push前の自動rebase。

## 画面開発

- `html-to-solid/`: HTML デモを SolidJS の TSX にするやり方。マークアップはツールで変換し、分割・状態・イベントだけを足す。

## 関数型プログラミング

- `fp-principles/`: 関数型設計の原則と、迷ったときの判断。この分野の正本であり、他のスキルはこれを参照する。

原則（根）の下に、書き方とチェックの仕方（中間）があり、その下に言語別のスキル（葉）がある。
中間の層は、今は独立したスキルを持たない。
言語に依らない内容が原則に書けなくなったときに、スキルへ分ける。

- 書き方
  - `fp-rust/`: 原則を Rust の `enum`、newtype、`Result`、typestate に当てはめる書き方。
- チェックの仕方
  - `fp-rust-check/`: Rust の機械チェック（clippy の設定と `deny` の組）と、Jev に聞く原子的な質問・判定表・測定結果。
