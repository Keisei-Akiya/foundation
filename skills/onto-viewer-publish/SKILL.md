---
name: onto-viewer-publish
description: Use when publishing a Turtle ontology to onto-viewer; one script runs `ttl3d` and uploads the HTML to R2.
---

# onto-viewer-publish

Turtle から `ttl3d` で自己完結の HTML を生成し、`onto-viewer` の R2 バケットへ置く。
`onto-viewer` の一覧は R2 の `*.html` を更新日時の降順で表示し、各行から HTML へ遷移できる。

## 手順

同梱の `publish.sh` が生成とアップロードを1回で行う。

```sh
CLOUDFLARE_ACCOUNT_ID=<account-id> \
  skills/onto-viewer-publish/publish.sh ontologies/blog-states.ttl 'ブログ状態モデル'
```

- 第1引数: Turtle ファイル。キーは `<ファイル名>.html`。
- 第2引数: 表示タイトル。省略時はファイル名。
- 前提: `ttl3d` と `cf` が PATH にあり、`cf` が認証済み。
- `CLOUDFLARE_API_TOKEN` は渡さない。期限切れの値を渡すと 401 になる。未設定なら `cf` が自身の認証を使い更新する。
- 成功すると `key` と `uploaded` を含む応答と `published: <name>.html` が出る。

## 規則

- キーは `<name>.html`。末尾が `.html` でないオブジェクトは一覧に出ない。
- 同じキーに置くと上書きされ、一覧の更新日時も更新される。
- HTML はリポジトリに入れない。R2 にだけ置く。
- アカウント ID と認証情報はスクリプトに埋め込まず、環境変数で渡す。
