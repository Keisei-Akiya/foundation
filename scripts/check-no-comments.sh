#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if hits=$(grep -rnE '^\s*//|\s//\s|/\*' src tests --include='*.rs'); then
  echo "$hits"
  echo "Rust コードにコメントを書かない。意図は名前と型で表す。" >&2
  exit 1
fi
