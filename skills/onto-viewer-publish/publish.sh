#!/usr/bin/env bash
set -euo pipefail

ttl="${1:?usage: publish.sh <file.ttl> [title]}"
name="$(basename "$ttl" .ttl)"
title="${2:-$name}"
bucket="${ONTO_VIEWER_BUCKET:-onto-viewer}"

out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
html="$out/$name.html"

ttl3d -o "$html" --title "$title" --color-by type "$ttl"

cf r2 buckets objects upload "$name.html" \
  --bucket-name "$bucket" \
  --file "$html" \
  --content-type 'text/html; charset=utf-8'

echo "published: $name.html"
