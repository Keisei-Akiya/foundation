# アプリケーション開発アーキテクチャ

このガイドは、fullstack TypeScript アプリケーションのモジュラーモノリスを対象とする。
業務機能を vertical slice としてまとめ、純粋な判断ロジックと入出力を分ける構成を推奨する。
これはアプリケーション開発向けの設計提案であり、foundation 自体の再構成を指示しない。
ここに示す構成や命名を唯一の正解とはしない。

## プロジェクト全体の構成

プロジェクト全体は、薄い組み立て層、業務を持つ module、横断基盤、共有契約、全体検査に分ける。
業務名はディレクトリ名に置く。
ファイル名は役割が固定されたものだけを使い、feature 名や処理名を重ねない。
`cancel-order.handler.ts` や `refund-amount.ts` のような業務名入りのファイル名は使わない。
型や関数の識別子には、必要に応じて業務名を使う。

各行の `#` 以降は、そのファイルやディレクトリの役割と、置かないものである。

```text
apps/
├── web/                                 # client の組み立てだけを行う。業務判断を置かない。
└── api/                                 # server の組み立てだけを行う。業務判断を置かない。
modules/
└── orders/                              # 業務上の能力と、そのデータ・不変条件の所有境界。
    ├── domain.ts                        # module 共有の純粋な業務概念と不変条件。I/O、UI、HTTP、DB、feature を import しない。
    ├── database/
    │   ├── tables.ts                    # この module が所有するテーブル定義。他 module は直接参照しない。
    │   └── migrations/                  # この module のテーブルの migration。
    ├── client.ts                        # 他 module や apps へ公開する client 側の入口。server を再公開しない。
    ├── server.ts                        # 他 module や apps へ公開する server 側の入口。client を再公開しない。
    ├── features/
    │   └── cancel-order/                # 利用者が実行する一つの業務操作。業務名はここに置く。
    │       ├── contract.ts              # ブラウザ安全な入出力 schema と型。ORM、秘密情報、server 専用の型を置かない。
    │       ├── client/
    │       │   ├── ui.tsx               # 表示。業務判断や永続化を置かない。
    │       │   ├── state.ts             # クライアント状態と reducer などの純粋な状態遷移。
    │       │   └── api.ts               # HTTP 呼び出しや query 連携。DB 操作や業務判断を置かない。
    │       ├── server/
    │       │   ├── rules.ts             # 明示された入力だけから判断を返す純粋関数。時計、乱数、DB、HTTP を使わない。
    │       │   ├── handler.ts           # load、純粋な計算、save の順に副作用を調整する。業務規則と transport の詳細を置かない。
    │       │   ├── persistence.ts       # database/tables.ts を使う SQL や ORM の読書きと変換。業務操作の可否を判断しない。
    │       │   └── route.ts             # transport、入力検証、認証、認可、応答。業務判断と DB の詳細を置かない。
    │       └── tests/                   # この feature のテスト。実装ディレクトリへ散らさず、ここに集める。
    │           ├── rules.test.ts        # 純粋な判断の単体検査。
    │           ├── state.test.ts        # クライアント状態遷移の単体検査。
    │           ├── handler.test.ts      # 副作用の調整の検査。
    │           ├── persistence.test.ts  # テスト用 DB を使う結合検査。
    │           ├── contract.test.ts     # 入出力 schema の検査。
    │           └── e2e.spec.ts          # この feature の利用者操作を、実ブラウザ、実 API、テスト用 DB で通して検査する。
    └── tests/                           # module 共有の検査だけ。feature のテストは各 feature の tests/ に置く。
        └── domain.test.ts               # 共有の業務概念と不変条件。外部サービスに依存しない。
packages/
└── contracts/                           # 複数の境界で共有するブラウザ安全な契約だけ。ORM、DB、秘密情報を置かない。
platform/                                # 業務を持たない横断基盤。業務名、module 名を import しない。
├── database/                            # DB 接続、transaction、テスト用 DB の作成。server 専用。
├── auth/                                # 認証。セッションとトークンの検証、ユーザーの識別。server 専用。
├── authorization/                       # 認可の仕組み。権限判定の枠組みだけを置き、業務ごとの権限規則は module に置く。
├── logging/                             # 構造化ログ、相関 ID の伝播。秘密情報や個人情報を出さないマスキングを含む。
├── observability/                       # トレース、メトリクス、エラー通知の送出。
├── config/                              # 環境変数の読み込みと型付き検証。秘密情報は server 専用の入口だけで読む。
├── http/                                # HTTP サーバーの共通処理、エラー応答の形式、リクエスト検証の接続。server 専用。
├── http-client/                         # 外部 API 呼び出しの共通処理。タイムアウト、リトライ、認証ヘッダ。
├── errors/                              # 共通のエラー型と Result 型。業務エラーは module に置く。
├── ui/                                  # 業務を持たない UI。デザイントークン、ボタンなどの部品、レイアウト、フォーム部品。client 専用。
├── client-runtime/                      # client の共通基盤。API クライアントの土台、query 設定、エラー境界、i18n。client 専用。
├── messaging/                           # 非同期処理の基盤。ジョブキュー、イベントの発行と購読の仕組み。業務イベントの定義は module に置く。
├── storage/                             # ファイルやオブジェクトの保存先の抽象。server 専用。
├── clock/                               # 時刻と乱数の取得。副作用の層から使い、純粋な関数へは引数で渡す。
└── test-support/                        # テスト用の共通部品。DB の初期化、テスト用ユーザー、fixture の組み立て。本番コードから import しない。
tooling/                                 # 依存境界の検査設定など、開発基盤の設定。
```

これは配置例であり、すべての feature に全ファイルを作る必要はない。
必要な役割のファイルだけを追加する。

依存方向は次のとおりとする。

- `apps` は `modules` の `client.ts` と `server.ts` を使い、`platform` と `packages` を使える。
- `modules` は `platform` と `packages` を使える。`apps` には依存しない。
- module 同士は、公開された `client.ts` と `server.ts` だけを通して使う。他 module の `features`、`database`、`domain.ts` を import しない。
- feature 同士は、兄弟の内部実装を import しない。
- `packages` と `platform` は `modules` に依存しない。
- e2e は `apps` を起動して外から操作し、他 module の内部を import しない。

platform の各ディレクトリは、実行される場所を明示する。
`ui/` と `client-runtime/` は client 専用であり、`database/`、`auth/`、`config/` などは server 専用である。
client から server 専用の platform を import しない。
platform 同士の依存は一方向にし、循環させない。
業務の判断が必要になったものは、platform ではなく module に置く。
全 module が使うとは限らないものは、必要になるまで作らない。

## 役割の運用規則

module 全体で共有する純粋な概念だけを `domain.ts` に置く。
feature の処理をすべて `domain.ts` に集めない。
特定の操作だけで使う規則は、その feature の `server/rules.ts` に置く。
時刻などの変化する値は引数で渡し、同じ入力には同じ判断を返す。

テーブル定義は module 直下の `database/` に置き、その module が所有する。
feature の `persistence.ts` は、所有 module のテーブル定義を使う。
他 module のテーブルは直接読み書きせず、公開された `server.ts` を通す。

`handler.ts` は副作用を含む調整役である。
関数を依存として注入しても、副作用を含む handler を純粋関数とは呼ばない。
純粋性は関数の境界で判断し、依存注入の有無で判断しない。

## テストの置き場所

feature のテストは、その feature の `tests/` に集め、実装ファイルの隣に置かない。
e2e も同じ `tests/` に置く。
module 共有の `domain.ts` のテストだけは、module 直下の `tests/` に置く。

- 単体検査: `rules.ts` と `state.ts` の純粋な判断を、DB やモックなしで検査する。数の中心はここに置く。
- 結合検査: `handler.ts` と `persistence.ts` を、テスト用 DB とともに検査する。
- 契約検査: `contract.ts` の入出力 schema を検査する。
- e2e: feature の利用者操作を、実ブラウザ、実 API、テスト用 DB で通して検査する。主要な経路を持つ feature に絞り、単体検査で足りるものには作らない。

worktree ごとに port と DB を分離し、e2e を並列に実行しても干渉しないようにする。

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

## 依存関係のグラフ

dependency-cruiser などの依存検査ツールで、次のグラフの矢印にない import を違反として検出する。
矢印は「import する側から、される側」を表す。
これは設計上の推奨であり、検査設定が導入済みという意味ではない。

### 層の依存

```mermaid
graph TD
  apps["apps/web, apps/api"]
  modules["modules/*"]
  platform["platform/*"]
  packages["packages/contracts"]
  apps --> modules
  apps --> platform
  apps --> packages
  modules --> platform
  modules --> packages
  platform -.->|禁止| modules
  packages -.->|禁止| modules
  modules -.->|禁止| apps
```

### module 間と feature 間の依存

```mermaid
graph LR
  subgraph orders["modules/orders"]
    oc["client.ts"]
    os["server.ts"]
    ofa["features/cancel-order"]
    ofb["features/place-order"]
    od["domain.ts"]
    odb["database/tables.ts"]
  end
  subgraph billing["modules/billing"]
    bs["server.ts"]
    bf["features/*"]
    bdb["database/tables.ts"]
  end
  oc --> ofa
  oc --> ofb
  os --> ofa
  os --> ofb
  ofa --> od
  ofb --> od
  ofa --> odb
  ofb --> odb
  ofa --> bs
  bs --> bf
  bf --> bdb
  ofa -.->|禁止| ofb
  ofa -.->|禁止| bdb
  ofa -.->|禁止| bf
```

### feature 内のファイル依存

```mermaid
graph TD
  subgraph client["client"]
    ui["ui.tsx"]
    state["state.ts"]
    api["api.ts"]
  end
  subgraph server["server"]
    route["route.ts"]
    handler["handler.ts"]
    rules["rules.ts"]
    persistence["persistence.ts"]
  end
  contract["contract.ts"]
  domain["../../domain.ts"]
  tables["../../database/tables.ts"]
  ui --> state
  ui --> api
  ui --> contract
  state --> contract
  api --> contract
  route --> handler
  route --> contract
  handler --> rules
  handler --> persistence
  handler --> contract
  rules --> domain
  persistence --> tables
  persistence --> domain
  client -.->|禁止| server
  rules -.->|禁止| persistence
  rules -.->|禁止| handler
```

検査で守る規則は次のとおりである。

- `client` は `server` を import しない。
- `rules.ts` と `state.ts` は `persistence.ts`、`handler.ts`、`api.ts`、DB、HTTP を import しない。
- `domain.ts` と `contract.ts` は他のどのファイルも import しない。
- 他 module のファイルは、公開された `client.ts` と `server.ts` 以外を import しない。
- 兄弟 feature のファイルを import しない。
- 循環依存を作らない。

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
