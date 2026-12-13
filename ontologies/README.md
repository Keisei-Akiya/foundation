# オントロジー

[判断モデルのオントロジー](decision-models.ttl)を Turtle で管理する。

ローカルでは、CI と同じ [open-ontologies v2.1.0](https://github.com/fabio-rovai/open-ontologies/releases/tag/v2.1.0) と `cargo install turtlefmt --version 0.1.2 --locked` で入れた `turtlefmt` を `PATH` に置く。
リポジトリのルートで `python3 scripts/check-turtle.py` を実行すると、このディレクトリ以下の `.ttl` をすべて検査する。
lefthook の pre-commit はステージした `.ttl` の内容だけを検査する。
書式エラーは `turtlefmt ontologies/decision-models.ttl` で整形し、再ステージする。
