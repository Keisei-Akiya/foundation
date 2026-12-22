# アプリケーション開発アーキテクチャ

fullstack TypeScript のモジュラーモノリスを、vertical slice と functional core / imperative shell で構成する提案である。
唯一の正解ではなく、foundation 自体の再構成も指示しない。

## 設計の思想

AI と開発する時代は、並列に作業できることが開発速度を大きく左右する。
並列に作業するには、変更どうしがぶつからない疎結合な構造が要る。
疎結合は、システムの拡張性と柔軟性も高める。
そのため module で業務を分け、その中を feature の vertical slice で分ける。

slice の切り方は、次の原文に沿う。

> Minimize coupling between slices, and maximize coupling in a slice.
> (Jimmy Bogard, [Vertical Slice Architecture](https://www.jimmybogard.com/vertical-slice-architecture/))

### DRY との向き合い方

feature で分けると、似たコードが複数の feature に現れる。
しかし DRY の原文が一つにせよと言うのは、コードの見た目ではなく知識である。

> Every piece of knowledge must have a single, unambiguous, authoritative representation within a system.
> (Andy Hunt, Dave Thomas, The Pragmatic Programmer。[Wikipedia](https://en.wikipedia.org/wiki/Don%27t_repeat_yourself) からの引用)

まとめるかどうかは、似ているかではなく、同じ理由で一緒に変わるかで判断する。

| 重複しているもの | 扱い |
| --- | --- |
| 業務の規則と不変条件 | 一つにして module の `domain.ts` に置く。 |
| client と server の間の契約 | 一つにして feature の `contract.ts` に置く。 |
| 認証やログなど、業務を持たない仕組み | 一つにして `platform/` に置く。 |
| 今は形が似ているだけの画面や手順 | feature ごとに書く。 |

人がコードを書く時代は、書く手間を減らす共通化に大きな価値があった。
AI は速くコードを書けるので、その価値は小さくなった。
一方で共通化は、feature どうしを結び付ける。
共有コードを変えると影響が複数の feature に及び、AI が読むべき範囲も広がり、並列の作業は衝突する。
機能ごとに分ければ、AI に渡す文脈を分離でき、影響範囲を feature の中に閉じ込められる。

誤った抽象化は、重複より高くつく。

> duplication is far cheaper than the wrong abstraction
> (Sandi Metz, [The Wrong Abstraction](https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction))

ただし重複にも費用はある。
書くのは速くなっても、review と検証の手間は残る。
同じ知識を複数の場所に書くと、AI は片方だけを直して他を見落とすことがある。
そのため知識の重複は許さず、偶然の類似だけを許す。

### 並列化を支える条件

分けるだけでは並列にならない。
次の条件も要る。

- 依存の許可を dependency-cruiser などで機械的に検査する。人の review だけでは境界が崩れる。
- route の束ね方、DB schema、契約のように複数の作業が触る場所を小さく保つ。
- feature ごとのテストで、他の feature を読まずに合否を確かめられるようにする。
- module の境界を業務に合わせる。一つの変更で毎回複数の module を直すなら、切り方を見直す。

### ファイルは関数型で組む

feature の中は、関数型プログラミングで組む。
業務の判断は純粋関数にして、DB や通信などの副作用は外側に寄せる。
純粋関数は入力と出力だけで理解でき、AI は少ない文脈で書いてテストできる。
具体的な分け方は「関数型の分け方」に書く。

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
    │   │   │   ├── ui.tsx               # 表示だけ。signal を受けて JSX を返す。通信や業務判断を置かない。
    │   │   │   ├── messages.ts          # この feature の文言。基準言語の辞書の型を他言語が満たす。直書きしない。
    │   │   │   ├── view.ts              # 表示用の値への純粋な変換。整形、表示可否の導出。
    │   │   │   ├── state.ts             # 状態の型と、何を変えるかを返す純粋関数。
    │   │   │   ├── form.ts              # 入力値の検証と初期値。contract.ts の schema を使う。
    │   │   │   ├── store.ts             # UI だけの状態と、server 状態の取得層(例: TanStack Query)を結ぶ。setter で更新を適用する。
    │   │   │   └── api.ts               # http-client の共通 fetch を使う HTTP 呼び出しと、server 状態の取得・更新の定義(例: queryOptions)。server の route.ts の型だけを import できる。
    │   │   ├── server/
    │   │   │   ├── rules.ts             # 明示された入力だけから判断を返す純粋関数。時計、乱数、DB、HTTP を使わない。
    │   │   │   ├── handler.ts           # load、純粋な計算、save の順に副作用を調整する。業務規則と transport の詳細を置かない。
    │   │   │   ├── persistence.ts       # database/tables.ts を使う SQL や ORM の読書きと変換。業務操作の可否を判断しない。
    │   │   │   └── route.ts             # transport、入力検証、認証、認可、応答。業務判断と DB の詳細を置かない。
    │   │   └── tests/                   # この feature のテスト。実装ディレクトリへ散らさず、ここに集める。
    │   │       ├── rules.test.ts        # 純粋な判断の単体検査。
    │   │       ├── state.test.ts        # 状態遷移の単体検査。
    │   │       ├── view.test.ts         # 表示用の変換の単体検査。
    │   │       ├── form.test.ts         # 入力検証の単体検査。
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
├── errors/                              # 共通のエラー型と Result 型。業務エラーは module に置く。
├── ui/                                  # 業務を持たない UI。デザイントークン、部品、アプリ全体の枠 layout.tsx、フォーム部品、共通の文言(保存、キャンセル等)。client 専用。
├── http-client/                         # client 専用。Hono の hc に渡す共通 fetch。認証ヘッダ、相関 ID、タイムアウト、リトライ、エラー応答の変換。
├── i18n/                                # client 専用。自前の薄い実装。言語の signal、辞書の型、Intl による日時・数値・複数形の整形。文言は持たない。
├── client-runtime/                      # client 専用の共通基盤。query 設定、エラー境界。通信と i18n は持たない。
├── messaging/                           # 非同期処理の基盤。ジョブキュー、イベントの発行と購読の仕組み。業務イベントの定義は module に置く。
├── storage/                             # ファイルやオブジェクトの保存先の抽象。server 専用。
├── clock/                               # 時刻と乱数の取得。副作用の層から使い、純粋な関数へは引数で渡す。
└── test-support/                        # テスト用の共通部品。DB の初期化、テスト用ユーザー、fixture の組み立て。本番コードから import しない。
tooling/                                 # 依存境界の検査設定など、開発基盤の設定。
```

## apps の構成

```text
apps/
├── web/                                 # SolidJS の CSR。client の組み立てだけ。
│   ├── index.html                       # Vite の入口。
│   ├── vite.config.ts                   # Vite と TanStack Router のプラグイン設定。
│   └── src/
│       ├── main.tsx                     # エントリポイント。providers と router を描画する。
│       ├── router.ts                    # createRouter。routeTree.gen.ts を渡す。
│       ├── routeTree.gen.ts             # TanStack Router が自動生成する。手で編集しない。
│       ├── providers.tsx                # i18n、query、認証状態の初期化と注入。platform の部品を組み合わせる。
│       └── routes/                      # TanStack Router のファイルベースルーティング。各ファイルは module の client.ts の画面を指すだけ。
│           ├── __root.tsx               # platform/ui の layout.tsx を使って Outlet を包むだけ。レイアウト自体は持たない。
│           └── index.tsx                # 画面ごとのルート。例。
└── api/                                 # Hono。server の組み立てだけ。
    └── src/
        ├── main.ts                      # エントリポイント。起動処理。
        ├── app.ts                       # app.route() で各 module の server.ts のルートを束ね、ミドルウェアを適用する。
        ├── middleware.ts                # 認証、ログ、相関 ID、エラー整形。platform の部品を差す。
        └── database.ts                  # platform/database で接続を作り、module に渡す。
```

各 `routes/` のファイルは画面を import して export するだけにし、業務判断、データ取得、文言を書かない。
`apps/` に業務名のファイルを置かない。
Hono は `app.route()` で、リソースごとのファイルを束ねる構成を勧めている。


![apps の依存](asset/apps.svg)

## 依存関係

矢印は import する側からされる側を表す。
図にある矢印だけを許可し、ない import はすべて違反とする。
dependency-cruiser などで矢印にない import を違反にする想定であり、設定は未導入である。

### 層

![層の依存](asset/layers.svg)

この図では `platform/` を一つの層として扱う。
client の code から server 専用の platform を import しない制限は、検査ルールで別に設ける。

### module 間

![module 間の依存](asset/modules.svg)

### feature 間

![feature 間の依存](asset/features.svg)

### feature 内のファイル

client から server へ許すのは、`api.ts` から `route.ts` への型のみの import だけで、Hono RPC の `AppType` のためである。

![feature 内のファイルの依存](asset/files.svg)

## 関数型の分け方

純粋な判断は `rules.ts`、`state.ts`、`view.ts`、`form.ts` に置く。時刻などは引数で受け取る。
失敗は例外でなく `Result` で返し、状態は判別共用体で表す。

![リクエストの処理の流れ](asset/flow.svg)

`handler.ts` がこの順に呼び、`rules.ts` には値だけを渡す。

状態は2種類に分ける。
server 状態は取得層(例: TanStack Query)のキャッシュが持ち、`createStore` へ写して二重に持たない。
UI だけの状態は `createSignal` や `createStore` が持つ。

![client のファイルの関係](asset/client.svg)

`state.ts` は新しい状態を丸ごと返さず、変更内容を返す。
Solid の store は setter で差分だけ更新でき、丸ごと作り直すとその利点を失う。

読み込みと保存の間の競合は純粋性では防げない。transaction、楽観ロック、DB 制約で守る。

## 文言

直書きせず、feature の `messages.ts` に置く。
共通の文言は `platform/ui/` に置き、feature 同士で `messages.ts` を import しない。
基準言語の辞書の型を他言語が満たさないと、コンパイルで落ちる。
整形は `Intl` を使い、言語は引数で受け取る純粋関数にする。
`ui.tsx` の文字列リテラルは lint で検出する。

## 参考資料

- Mark Seemann, [Impureim sandwich](https://blog.ploeh.dk/2020/03/02/impureim-sandwich/)。純粋な計算を副作用の前後に置く構成を説明する。
- DORA, [Loosely coupled teams](https://dora.dev/capabilities/loosely-coupled-teams/)。独立して変更、検査、リリースできるアーキテクチャの成果を説明する。
- Scott Wlaschin, [Domain Modeling Made Functional の OrderTakingEvolved サンプル](https://github.com/swlaschin/DomainModelingMadeFunctional/tree/master/src/OrderTakingEvolved)。型、API、実装を分けるドメイン設計の例を示す。
- OpenAI, [Harness engineering](https://openai.com/index/harness-engineering/)。リポジトリの構造、ツール、feedback loopをエージェント開発の環境として扱う事例を紹介する。
- Anthropic, [Building a C compiler with parallel Claudes](https://www.anthropic.com/research/building-c-compiler)。並行作業でのタスク分担、テスト、調整の経験を報告する。
- Feature-Sliced Design, [Slices and segments](https://feature-sliced.design/docs/reference/slices-segments)。ui / api / model / lib / config を標準のセグメント名とし、`components` や `hooks` のような技術名だけの命名を避けるよう求める。
- alan2207, [Bulletproof React の AGENTS.md](https://github.com/alan2207/bulletproof-react/blob/master/AGENTS.md)。feature ごとに api / components / hooks / stores などを持たせ、feature 同士の import を禁じる構成を示す。
- Juntao Qiu, [Headless Component](https://martinfowler.com/articles/headless-component.html)。非視覚的なロジックと状態管理を取り出し、見た目から分離するパターンを説明する。
- Kent C. Dodds, [Colocation](https://kentcdodds.com/blog/colocation)。関連するコードをできるだけ近くに置く原則を説明する。
- SolidJS, [Stores](https://docs.solidjs.com/concepts/stores)。コレクションを作り直さず、setter で差分だけ更新する形を勧める。
- SolidJS, [Props](https://docs.solidjs.com/concepts/components/props)。props の分割代入はリアクティブ性を壊しうるため推奨しないとする。
- TanStack, [Query Options (Solid)](https://tanstack.com/query/v5/docs/framework/solid/guides/query-options)。`queryKey` と `queryFn` を `queryOptions` で一か所にまとめる方法を説明する。
- Hono, [RPC](https://hono.dev/docs/guides/rpc)。server の `AppType` を型として client に共有し、型付きで呼び出す方法を説明する。
- TanStack, [File-Based Routing](https://tanstack.com/router/latest/docs/routing/file-based-routing)。`routes/` 配下のファイル名でルートを定め、`__root.tsx` をルートの枠とする。`routeTree.gen.ts` は自動生成される。
- Hono, [Best Practices](https://hono.dev/docs/guides/best-practices)。`app.route()` でリソースごとのファイルを束ねる構成を勧める。
