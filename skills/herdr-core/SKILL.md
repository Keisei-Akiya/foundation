---
name: herdr-core
description: Use when delegating work to other coding agents via `hc` (herdr-core). Run `hc --skill` first.
---

# herdr-core

`hc` は herdr-core の CLI である。
永続する端末でプログラムやエージェントを動かし、人間は iPhone や PC の Herdr アプリから同じ端末に接続して見る、介入する。
旧来の端末多重化ツール `herdr` とは別物である。
このスキルは `hc` の使い方を複製しない。
手順は `hc` 自身が出す公式マニュアルを正とする。

## 必要条件

- `hc`（herdr-core）がインストール済みで、`hc ls` が JSON を返すこと。
- このスキルは `hc` をインストールせず、Herdr アプリや設定を変更しない。

## 使う前に

1. `hc --skill` を実行して出力を読む。マニュアルはバージョンごとに変わるため、スキル側に写さない。
2. `hc templates` で、役割が合う template（reviewer など）があるか確認する。
3. 引数の詳細は `hc <command> --help` で確認する。

## 要点

出典は `hc --skill`（hc 0.1.22）。

- 子エージェントは必ず `--bg` と `--name` を付けて起動する。`--bg` が無いと子の画面全体が出力に流れ込む。
- 最初の指示は `run` の引数に含める。起動直後のエージェントへの `send` は落ちることがある。
- 待機に sleep やポーリングを使わない。`hc wait <t>` か `hc wait --children all|any` を使う。
- 完了報告の宛先は `hc send $HC_TERMINAL_ID` と書き、子に自分の端末へ戻させる。
- 子は対話モードで起動する。`-p` のような一回きりの出力モードは使わない。人間が見て介入できなくなる。
- 子に、さらにエージェントを起動させない。明示的に任せる場合だけ許す。
- 子は親が終了すると終了する。残す場合だけ `--outlive-parent` を付ける。

```sh
hc run --bg --name fix --cwd /path/to/repo claude "x.rs の失敗テストを直す。他のファイルは触らず、エージェントも起動しない。完了または詰まったら hc send $HC_TERMINAL_ID で報告する。"
hc wait fix
hc read --lines 40 fix
```

## 人間側の画面

- 端末の一覧と操作は、Herdr アプリ（PC・iPhone）が herdr-core に SSH で接続して行う。
- 他のマシンは `hc machine add user@host` で追加し、`hc run --on <machine>` で使う。
- ウィンドウ配置は `hc` の範囲外で、`herdr-app --skill` が扱う。
- iPhone アプリのバナーは、公式ページではアプリを開いている間の通知として説明されている。バックグラウンドの push は記載がない。

## 状態の報告

Hermes の状態を Herdr に出す仕組みは、Hermes 側のプラグインで入れる（本リポジトリの対象外）。
