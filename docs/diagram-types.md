# 図の型を追加する

図の型は `src/diagram/<type>.rs` に分け、`src/diagram.rs` から CLI の型名で振り分ける。
各モジュールは独立した `Document` と `Body`、検証、描画、部分操作を持つ。
共通の保存先は `diagram::home` と `tree::path` を使い、書き込みは `tree::atomic_write` を使う。

## 型ごとに実装するもの

- `Document` は `version`、`type`、`title`、型固有の `body` を持たせる。
- `validate` は未知フィールド、型とバージョン、識別子、必須項目、件数と文字数の上限などを検証する。
- `render` は幅指定を受け、Unicode の表示幅を考慮して整形する。省略や折り返しをした場合は出力で明示する。
- CLI は `create`、部分変更、`render` など型に必要な動詞を公開する。部分変更は読み込み、変更、検証、atomic write の順に行う。
- 統合テストは `tests/logic_<type>_cli.rs` に置き、実行ファイルの標準出力、終了コード、生成ファイルを検証する。

新しい型を追加するときは、既存型のロジックを共通化する前に各型の受け入れ条件を確認する。
既存型に型固有でない処理が重複した場合に限り、共通化を検討する。

## 現在の型

| CLI 型 | モジュール | 表示目的 |
| --- | --- | --- |
| `tree` | `src/diagram/tree.rs` | 階層・論理の筋道 |
| `flow` | `src/diagram/flow.rs` | 有向の手順・状態遷移と分岐 |
| `sequence` | `src/diagram/sequence.rs` | メッセージの順序と参加者間のやりとり |
| `table` | `src/diagram/table.rs` | 対比・比較マトリクス |
| `quadrant` | `src/diagram/quadrant.rs` | 2軸上の位置づけ |
| `checklist` | `src/diagram/checklist.rs` | 項目と進捗の確認 |
| `timeline` | `src/diagram/timeline.rs` | 日付順の出来事と経過 |

判断モデルの型選択は #177 の担当範囲である。
選択肢を更新するときは `table` を「対比」分類に含める。
分類・型の選択に失敗した場合は `none` とし、通常のテキストに戻す。
