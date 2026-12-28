---
name: diagram-messaging
description: Use when messaging the user. Lead with diagrams and trees.
---

# diagram-messaging

人へのメッセージは図を中心に組み立てる。
テキストだけにするのは、結論と図に収まらない内容に限る。
構造がない一行の事実なら、短いテキストだけで答える。

図を見せるときは、Hermes アプリで `::preview{file="/abs.html"}` を使う。
表示先が HTML を描画できない場合は PNG を使う。
関係を示すときはグラフを使う。
理由や分解を示すときはロジックツリーを使う。
システムを示すときはアーキテクチャ図を使う。

## ロジックツリー

上から下へ、抽象から具体へ並べる。
兄弟ノードは一つの分割軸で MECE にする。
送信前に兄弟ノードの MECE を確認する。
線と箱は中央に配置し、箱の中の文字は横書きで左揃えにする。
長いラベルは改行して箱の幅を抑える。

ツリーは `foundation diagram tree create/add` で作り、`render ID --html` で描画する。
出力されたパスを `::preview` に指定する。
