---
name: install-third-party-skill
description: Use when installing and locking third-party skills.
---

# 他者スキルのインストール

## 手順

1. 作者のリポジトリと導入するスキル名を特定する。
   `npx skills add <source> --list` で候補を確認し、対象が不明なら利用者に尋ねる。
2. `npx skills list -g` と `hermes skills list` で同名の既存スキルを確認する。
   既存のものを上書きする場合は停止し、利用者に確認する。
3. `npx skills add <source> --global --agent hermes-agent --skill <name> --yes --json` を実行する。
   出力の各 `status`、`name`、`path` を確認する。
   複数の対象がある場合は、それぞれの結果を確認する。
4. インストール成功ごとに `hermes curator lock <name>` を実行する。
   `hermes curator status` と `skill_view` で、各名前のロックと読み込みを確認する。
   同名の別スキルがある場合は、読み込まれたファイルのパスがインストール先と一致することも確認する。
5. インストール元、名前、保存先とロック結果を報告する。
   インストールまたはロックが失敗したものは未完了として報告する。

`npx skills` の Hermes Agent 向け導入は `~/.agents/skills` と Hermes 側の両方にファイルを作る場合がある。
既存の単一正本やリンクを上書きしない。
ロックはエージェントによる通常の編集を防ぐポリシーであり、ファイルシステムの強制的なアクセス制限ではない。
