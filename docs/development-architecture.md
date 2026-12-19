# アプリケーション開発アーキテクチャ

このガイドは、fullstack TypeScript アプリケーションのモジュラーモノリスを対象とする。
業務機能を vertical slice としてまとめ、純粋な判断ロジックと入出力を分ける構成を推奨する。
これはアプリケーション開発向けの設計提案であり、foundation 自体の再構成を指示しない。
ここに示す構成や命名を唯一の正解とはしない。

## module と feature を分ける

module は業務上の能力と、その能力が所有するデータや不変条件をまとめる境界である。
feature は利用者が実行する一つの業務操作であり、必要な client、server、永続化の処理を同じ feature に置く。
たとえば注文の取消しは `orders` module の `cancel-order` feature として配置する。

業務名はディレクトリ名に置く。
役割が固定されたファイル名を使い、feature 名や処理名をファイル名に重ねない。
`cancel-order.handler.ts` や `refund-amount.ts` のような業務名入りのファイル名は使わない。
型や関数の識別子には、必要に応じて業務名を使う。

```text
modules/
  orders/
    domain.ts
    domain.test.ts
    features/
      cancel-order/
        contract.ts
        client/
          ui.tsx
          state.ts
          api.ts
        server/
          rules.ts
          handler.ts
          persistence.ts
          route.ts
          rules.test.ts
          handler.test.ts
          persistence.test.ts
```

これは配置例であり、すべての feature に全ファイルを作る必要はない。
必要な役割のファイルだけを追加する。

## ファイルの役割を保つ

| ファイル | 役割 | 置かないもの |
| --- | --- | --- |
| `domain.ts` | module 内で共有する純粋な業務概念と不変条件を定義する。 | I/O、UI、HTTP、DB、feature 固有処理を置かない。 |
| `domain.test.ts` | module の共有業務概念と不変条件を検査する。 | 外部サービスに依存しない。 |
| `contract.ts` | feature のブラウザ安全な入出力 schema と型を定義する。 | ORM、秘密情報、server 専用の実装を置かない。 |
| `client/ui.tsx` | feature の表示を定義する。 | 業務判断や永続化を置かない。 |
| `client/state.ts` | クライアント状態と reducer などの状態遷移を定義する。 | server 専用コードや秘密情報を置かない。 |
| `client/api.ts` | HTTP 呼び出しや query 連携を行う。 | DB 操作やserver専用の業務判断を置かない。 |
| `server/rules.ts` | 明示された入力だけから業務上の判断を返す純粋関数を定義する。 | 時計、乱数、DB、HTTPなどの隠れた入力を使わない。 |
| `server/handler.ts` | load、純粋な計算、save の順に副作用を調整する。 | transport 固有の検証や応答形式を扱わない。 |
| `server/persistence.ts` | SQLやORMによる読書きと、DB表現との変換を行う。 | 業務操作の可否を判断しない。 |
| `server/route.ts` | transport、入力検証、認証、認可、応答の境界を担う。 | 業務判断やDB実装の詳細を扱わない。 |
| `*.test.ts` | 対応する役割の振る舞いを検査する。 | 実装詳細に結びついた過剰な検査をしない。 |

module 全体で共有する純粋な概念だけを `domain.ts` に置く。
`domain.ts` は I/O、UI、HTTP、DB、feature を import しない。
feature の処理をすべて `domain.ts` に集めない。
特定の操作だけで使う規則は、その feature の `server/rules.ts` に置く。
時刻などの変化する値は引数で渡し、同じ入力には同じ判断を返す。

`handler.ts` は副作用を含む調整役である。
関数を依存として注入しても、副作用を含む handler を純粋関数とは呼ばない。
純粋性は関数の境界で判断し、依存注入の有無で判断しない。

## 関数型の観点で feature の中を分ける

feature の内側は、純粋な層と副作用の層に分ける。
この分け方は [fp-principles](../skills/fp-principles/SKILL.md) の原則に従う。

| 層 | ファイル | 性質 |
| --- | --- | --- |
| 型と不変条件 | `domain.ts`、`contract.ts` | 値の形を決める。副作用を持たない。 |
| 純粋な判断 | `server/rules.ts`、`client/state.ts` | 値を受け取り値を返す。同じ入力には同じ結果を返す。 |
| 副作用 | `server/handler.ts`、`server/persistence.ts`、`server/route.ts`、`client/api.ts` | 読む、書く、通信する。判断は持たせない。 |
| 表示 | `client/ui.tsx` | 状態を描画し、イベントを `state.ts` へ渡す。 |

次の規則を守る。

- 先に型を書く。
  取りうる状態は判別共用体で列挙し、`boolean` の組み合わせで表さない。
  ID や金額は専用の型にし、検証は値を作る境界で一度だけ行う。
- 想定できる失敗は例外にせず、`Result` のような戻り値の型で返す。
  `rules.ts` の業務エラーは、呼び出し側が扱わないとコンパイルできない形にする。
- `rules.ts` と `state.ts` は、時刻、乱数、環境変数を内部で読まない。
  必要な値は引数で受け取る。
- 値は変更せず、新しい値を返す。
  `rules.ts` は DB を更新せず、更新すべき内容を値として返す。
- `handler.ts` は、読み込み、純粋な計算、保存の順に並べるだけにする。
  業務規則を `handler.ts` に書かない。
- 分岐はデータの形に対する場合分けで書き、網羅性を型検査に任せる。
  `default` で残りを受けて、後から増えた variant を黙って通さない。
- class、継承、共有された可変状態を、feature の内側に持ち込まない。
  可変状態は副作用の層に閉じ込める。

判断の目安は「同じ入力で、いつ呼んでも同じ結果か」である。
違う関数は副作用の層に置くか、原因を引数に出す。

この構成は、`rules.ts` を DB やモックなしで単体検査できる点が利点になる。
読み込みと保存の間の競合は純粋性では防げないため、後述のとおり transaction や制約で守る。

## 依存方向を守る

client は `server` を直接または推移的にimportしない。
型だけの import もセキュリティ境界にはならないため、ブラウザへ漏らせない実装や秘密を `server` に閉じ込める。
`contract.ts` はブラウザとserverの共有契約に限り、server専用の型を輸出しない。

client と server の両方を再公開する混在 barrel を作らない。
公開entrypointが必要な場合は、`client.ts` と `server.ts` のように境界ごとの固定役割名で分ける。
兄弟featureの内部実装を deep import しない。
別moduleの機能が必要な場合は、そのmoduleが明示した公開APIだけを使う。

これらの境界は設計上の推奨であり、依存制約をCIで検査する仕組みがすでに導入されているという意味ではない。
allowlistやimport graphによる検査を追加する場合は、対象と例外を明示する。
静的検査だけで純粋性、業務境界、正しさを証明できるとはみなさない。

## module がデータと不変条件を所有する

feature ごとに永続化コードを置くことは、同じ共有テーブルをfeatureごとに独立所有することを意味しない。
データとその不変条件はmoduleが所有する。
複数featureが同じデータを変更する場合は、その所有境界を越えて整合性を保つAPIと処理を定める。

transaction、楽観ロック、制約などを使い、同時更新でも不変条件を守る。
「読み込み、判断、保存」の間に競合が起きるなら、単独の純粋な判断だけでは整合性を保証できない。
DB制約やtransactionを含め、実際の更新経路で不変条件を守る。

複数featureに影響するschema、migration、registry、lockfileなどの共有変更は、同時作業者と調整する。
worktree、runtime、test dataを作業単位ごとに分離する。
受け入れテストではfeature単体だけでなく、必要なmodule間の接続も確認する。

## 規約を広げる前に既存の役割を見直す

役割名を固定すると、業務名からファイルを探しやすくなり、無関係な構成の増殖を抑えられる。
一方で、`handler.ts` などの同名ファイルが増え、一覧だけでは内容を区別しにくくなる。
その場合も `refund-amount.ts` のような任意の業務ファイル名を増やさない。
実際に必要な役割を確認し、規約を変える場合はこのガイドの許可リストを更新する。

module内の機能追加が困難になった場合は、まず境界、依存方向、責務の重複を見直す。
CQRS、event sourcing、class、特定のweb frameworkを一律の前提にはしない。
必要性を個別に示せる場合に限って採用する。

## 根拠と設計提案を区別する

純粋な計算を入出力の間に置く構成は、入出力の影響を絞り、計算を単独で検査するための選択肢である。
Mark Seemann はこの構成を impure/pure/impure sandwich として説明する。
DORAは、他チームとの細かな調整を減らし、独立して変更、検査、リリースできる設計を、loosely coupled architecture の成果として説明する。

これらの資料は、本ガイドの固定ファイル名や TypeScript のディレクトリ構成を定めていない。
固定の役割名、module内の配置、import境界は、このガイドが採る推奨規約である。
普遍的な関数型プログラミングの規則や唯一最適な構成として扱わない。

## 参考資料

- Mark Seemann, [Impureim sandwich](https://blog.ploeh.dk/2020/03/02/impureim-sandwich/)。純粋な計算を副作用の前後に置く構成を説明する。
- DORA, [Loosely coupled teams](https://dora.dev/capabilities/loosely-coupled-teams/)。独立して変更、検査、リリースできるアーキテクチャの成果を説明する。
- Scott Wlaschin, [Domain Modeling Made Functional の OrderTakingEvolved サンプル](https://github.com/swlaschin/DomainModelingMadeFunctional/tree/master/src/OrderTakingEvolved)。型、API、実装を分けるドメイン設計の例を示す。
- OpenAI, [Harness engineering](https://openai.com/index/harness-engineering/)。リポジトリの構造、ツール、feedback loopをエージェント開発の環境として扱う事例を紹介する。
- Anthropic, [Building a C compiler with parallel Claudes](https://www.anthropic.com/research/building-c-compiler)。並行作業でのタスク分担、テスト、調整の経験を報告する。
