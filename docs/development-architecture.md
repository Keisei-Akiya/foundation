# アプリケーション開発アーキテクチャ

fullstack TypeScript のモジュラーモノリスを、vertical slice と functional core / imperative shell で構成する提案である。
唯一の正解ではなく、foundation 自体の再構成も指示しない。

## ディレクトリ構成

業務名はディレクトリ名に置く。ファイル名は固定の役割名だけにする。

```text
apps/
├── web/                                 # client の組み立てだけを行う。業務判断を置かない。
└── api/                                 # server の組み立てだけを行う。業務判断を置かない。
modules/
└── module-a/                            # 業務上の能力と、そのデータ・不変条件の所有境界。
    ├── domain.ts                        # module 共有の純粋な業務概念と不変条件。I/O、UI、HTTP、DB、feature を import しない。
    ├── database/
    │   ├── tables.ts                    # この module が所有するテーブル定義。他 module は直接参照しない。
    │   └── migrations/                  # この module のテーブルの migration。
    ├── client.ts                        # 他 module や apps へ公開する client 側の入口。server を再公開しない。
    ├── server.ts                        # 他 module や apps へ公開する server 側の入口。client を再公開しない。
    ├── features/
    │   ├── create-a/                    # 利用者が実行する一つの業務操作。業務名はここに置く。
    │   │   ├── contract.ts              # ブラウザ安全な入出力 schema と型。ORM、秘密情報、server 専用の型を置かない。
    │   │   ├── client/
    │   │   │   ├── ui.tsx               # 表示。業務判断や永続化を置かない。
    │   │   │   ├── state.ts             # クライアント状態と reducer などの純粋な状態遷移。
    │   │   │   └── api.ts               # HTTP 呼び出しや query 連携。DB 操作や業務判断を置かない。
    │   │   ├── server/
    │   │   │   ├── rules.ts             # 明示された入力だけから判断を返す純粋関数。時計、乱数、DB、HTTP を使わない。
    │   │   │   ├── handler.ts           # load、純粋な計算、save の順に副作用を調整する。業務規則と transport の詳細を置かない。
    │   │   │   ├── persistence.ts       # database/tables.ts を使う SQL や ORM の読書きと変換。業務操作の可否を判断しない。
    │   │   │   └── route.ts             # transport、入力検証、認証、認可、応答。業務判断と DB の詳細を置かない。
    │   │   └── tests/                   # この feature のテスト。実装ディレクトリへ散らさず、ここに集める。
    │   │       ├── rules.test.ts        # 純粋な判断の単体検査。
    │   │       ├── state.test.ts        # クライアント状態遷移の単体検査。
    │   │       ├── handler.test.ts      # 副作用の調整の検査。
    │   │       ├── persistence.test.ts  # テスト用 DB を使う結合検査。
    │   │       ├── contract.test.ts     # 入出力 schema の検査。
    │   │       └── e2e.spec.ts          # この feature の利用者操作を、実ブラウザ、実 API、テスト用 DB で通して検査する。
    │   └── read-a/                      # create-a と同じ構造。必要な役割のファイルだけを置く。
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

## 依存関係

矢印は import する側からされる側を表す。点線は禁止である。
dependency-cruiser などで矢印にない import を違反にする想定であり、設定は未導入である。

### 層

```mermaid
graph TD
  apps["apps/web, apps/api"]
  modules["modules/*"]
  subgraph platform["platform/*"]
    pc["client 専用: ui, client-runtime"]
    ps["server 専用: database, auth, authorization, config, http, storage"]
    pb["共通: logging, observability, errors, clock, messaging, http-client"]
  end
  packages["packages/contracts"]
  apps --> modules
  apps --> platform
  apps --> packages
  modules --> platform
  modules --> packages
  pc --> pb
  ps --> pb
  pc -.->|禁止| ps
  platform -.->|禁止| modules
  packages -.->|禁止| modules
  modules -.->|禁止| apps
```

### module と feature

```mermaid
graph LR
  subgraph ma["modules/module-a"]
    oc["client.ts"]
    os["server.ts"]
    ofa["features/create-a"]
    ofb["features/read-a"]
    od["domain.ts"]
    odb["database/tables.ts"]
  end
  subgraph mb["modules/module-b"]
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

### feature 内のファイル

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

## 関数型の分け方

純粋な判断は `rules.ts` と `state.ts` に置く。時刻などは引数で受け取る。
失敗は例外でなく `Result` で返し、状態は判別共用体で表す。

```mermaid
graph LR
  req["リクエスト"] --> route["route.ts<br/>検証・認可"]
  route --> load["persistence.ts<br/>読む"]
  load --> rules["rules.ts<br/>純粋な判断"]
  rules --> save["persistence.ts<br/>条件付きで書く"]
  save --> res["応答"]
  classDef pure fill:#d4f4dd,stroke:#2d7a46
  classDef effect fill:#fde2e2,stroke:#b03a3a
  class rules pure
  class route,load,save effect
```

緑は純粋、赤は副作用。`handler.ts` が赤の順序を組み立て、緑には値だけを渡す。

読み込みと保存の間の競合は純粋性では防げない。transaction、楽観ロック、DB 制約で守る。

## 参考資料

- Mark Seemann, [Impureim sandwich](https://blog.ploeh.dk/2020/03/02/impureim-sandwich/)。純粋な計算を副作用の前後に置く構成を説明する。
- DORA, [Loosely coupled teams](https://dora.dev/capabilities/loosely-coupled-teams/)。独立して変更、検査、リリースできるアーキテクチャの成果を説明する。
- Scott Wlaschin, [Domain Modeling Made Functional の OrderTakingEvolved サンプル](https://github.com/swlaschin/DomainModelingMadeFunctional/tree/master/src/OrderTakingEvolved)。型、API、実装を分けるドメイン設計の例を示す。
- OpenAI, [Harness engineering](https://openai.com/index/harness-engineering/)。リポジトリの構造、ツール、feedback loopをエージェント開発の環境として扱う事例を紹介する。
- Anthropic, [Building a C compiler with parallel Claudes](https://www.anthropic.com/research/building-c-compiler)。並行作業でのタスク分担、テスト、調整の経験を報告する。
