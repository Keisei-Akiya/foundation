---
name: bws-user-shell-secrets
description: Use when a task needs bws secrets. User runs bws.
---

# bws-user-shell-secrets

bws（Bitwarden Secrets Manager CLI）の secret が必要な作業では、エージェントは bws を実行しない。
ユーザーが自分のシェルで実行し、エージェントはコピペ用のコマンドを渡す。

## 常に守ること

- エージェントは `bws` を実行しない。例外は `bws --help` のみ。
- トークンと secret の値は、要求も表示も記録もしない。コマンド例では `<TOKEN>`、`<secret-id>` のプレースホルダを使う。
- トークンの置き場所を提案する前に、既存の利用元を `grep -rn` で調べる。
- `~/.config/hermes-bws/token` は gateway（systemd の `EnvironmentFile=`）と `rclone-r2-credential` が使う。編集も削除もしない。中身も読まない。

## secret をコマンドへ渡す手順

1. ユーザーのシェルで、そのセッションだけ認証する。
   - bash: `read -rs BWS_ACCESS_TOKEN && export BWS_ACCESS_TOKEN`
   - fish: `read -s -P "token: " t; set -x BWS_ACCESS_TOKEN $t; set -e t`
2. `bws run [--project-id <id>] -- bash -c '...'` を使う。
   - 各 secret が key 名の環境変数として子プロセスに渡る。
   - コマンド全体をシングルクォートで囲み、展開を子プロセス側で行う。
3. `bws secret get` が取るのは UUID であり、key 名ではない。key 名を渡すと `invalid character: found '_'` で失敗する。
   - 名前で引くなら次を使う。
   - `bws secret list | jq -r --arg k NAME '.[]|select(.key==$k)|.value'`
4. 読めるのは、その machine account が権限を持つプロジェクトだけ。変数が空でないかを確認してから、接続先を疑う。

## トークンを関数に書いて常設する（bash）

毎回の入力を省く場合は、`~/.bashrc` に関数を書く。
トークンはファイル参照ではなく、関数の中に平文で書く。
その関数の実行中だけ環境変数に入るので、他のコマンドには漏れない。

```bash
bwsx() {
  BWS_ACCESS_TOKEN='<TOKEN>' bws "$@"
}
```

`<TOKEN>` の置き換えはユーザーが自分で行う。エージェントは値を扱わない。

fish で同じことをする場合は `~/.config/fish/functions/bwsx.fish` に書く。
fish の関数は bash では効かないので、使うシェルの側に書く。

```fish
function bwsx
    env BWS_ACCESS_TOKEN='<TOKEN>' bws $argv
end
```

注意点を次に挙げる。

- 平文のトークンがシェル設定に残る。`chmod 600 ~/.bashrc` にする。
- `~/.bashrc` を dotfiles のリポジトリにコミットしない。
- `set -Ux` や `~/.bashrc` の `export` で常設しない。子プロセス全部に漏れる。
- 専用の machine account を使う。権限は Read のみにし、`--project-id` で絞る。Hermes 用のトークンとは分ける。

使い方の例を次に示す。

```bash
bwsx run --project-id <project-id> -- bash -c 'curl -s -o /dev/null -w "%{http_code}\n" \
  -H "CF-Access-Client-Id: $CF_ACCESS_CLIENT_ID" \
  -H "CF-Access-Client-Secret: $CF_ACCESS_CLIENT_SECRET" \
  https://<host>/<path>'
```

## 落とし穴

- `Missing access token` は `BWS_ACCESS_TOKEN` が未設定である。
- `Is the wrong version` は、値がアクセストークンの形（`0.<uuid>.<secret>:<key>`）になっていない。
  - 空白や改行の混入を疑う。
  - `KEY=` の接頭辞も疑う。EnvironmentFile 形式のファイルを `$(cat FILE)` で読むと起きる。
  - そのようなファイルは `set -a; . FILE; set +a` で読む。
  - 値を出さずに形を確かめる。先頭 2 文字が `0.` で、ドットが 2 個なら正しい。
  - 原因は、エラー文からの推測である。bws の公式ドキュメントには説明がない。
- Cloudflare Access の保護下にある API は、Service Token（`CF-Access-Client-Id` と `CF-Access-Client-Secret`）と、Service Auth のポリシーが必要になる。足りないと、ログイン画面への 302 が返る。`curl -w '%{http_code}'` で確認できる。
