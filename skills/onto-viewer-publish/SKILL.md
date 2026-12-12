---
name: onto-viewer-publish
description: Use when publishing a Turtle ontology to onto-viewer; generate HTML with `ttl3d`, then put it in the R2 bucket.
---

# onto-viewer-publish

Turtle から `ttl3d` で自己完結の HTML を生成し、`onto-viewer` の R2 バケットへ置く。
`onto-viewer` の一覧は R2 の `*.html` を更新日時の降順で表示し、各行から HTML へ遷移できる。

## 手順

1. `ttl3d` で HTML を生成する。

```sh
ttl3d -o <out-dir>/<name>.html --title "<表示名>" --color-by type <file>.ttl
```

2. R2 の REST API で、バケット `onto-viewer` へ同じキーで置く。

```sh
curl -sS -X PUT \
  -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" \
  -H "Content-Type: text/html; charset=utf-8" \
  --data-binary @<out-dir>/<name>.html \
  "https://api.cloudflare.com/client/v4/accounts/$CLOUDFLARE_ACCOUNT_ID/r2/buckets/onto-viewer/objects/<name>.html"
```

3. 応答の `"success":true` と `uploaded` を確認する。

## 規則

- キーは `<name>.html`。末尾が `.html` でないオブジェクトは一覧に出ない。
- キーが一覧の表示名になる。意味の分かる名前にする。
- 同じキーに置くと上書きされ、一覧の更新日時も更新される。
- HTML はリポジトリに入れない。R2 にだけ置く。
- `cf r2` には、オブジェクトを置くサブコマンドが無い。
