# 推奨する外部Hermesプラグイン

この一覧は `foundation` とは別に導入する外部Hermesプラグインを紹介する。
`foundation` には含まれず、自動インストールもされない。

## CC Safety Net

Hermesのツール呼び出し前にコマンドやファイル操作を検査し、既知の破壊的操作や認識する秘密情報へのアクセスを止めるプラグインである。
対応OSはmacOSとLinuxである。

公式の手順に従い、次のコマンドで導入する。

```sh
npx -y cc-safety-net@latest install --hermes-agent
```

導入後はHermesを再起動してプラグインを読み込み、次のコマンドで導入状態を確認する。

```sh
npx cc-safety-net doctor
```

通常の監督下セッションでは既定の `standard` モードを使う。
このモードは既知の破壊的コマンドを止めるが、敵対的・動的な入力への防御はベストエフォートである。
たとえばプロジェクト内の一部の `rm -r` は既定で許可されるため、すべての削除を止めるものではない。

Hermesの `approvals.deny` に設定する `rm` の拒否ルールとは別の仕組みであり、併用できる。
そのルールはHermes側の追加制約として維持し、CC Safety Netが代替または上書きすると考えない。

保護範囲には限界がある。
Hermes連携が検査するのは `terminal`、`read_file`、`write_file`、`patch` の呼び出しであり、他のツールや利用者が入力する `!command` は対象外である。
プラグインがHermesに読み込まれていない場合も検査されない。
また、プロセスを隔離せず、ネットワーク通信も制御しないため、任意のバイナリの内部動作やデータ持ち出しを網羅的に防ぐものではない。

リンクされたGit worktreeではworktreeモードが破棄操作の一部の制限を緩和し、ローカルの `git reset --hard` などを許可する。
worktreeモードを有効にする場合は、ローカル変更の破棄を許す点を理解して使う。

公式資料:

- [Hermes Agentへのインストール](https://ccsafetynet.com/docs/installation/hermes-agent)
- [安全レベルとworktreeモード](https://ccsafetynet.com/docs/configuration/modes)
- [既知の制限](https://ccsafetynet.com/docs/guides/known-limitations)
