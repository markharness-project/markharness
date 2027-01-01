# 書式設定仕様

markharness が扱う入力ファイルの書式と、`status --json` の出力の形を定める。保存するのは、Requirement、Feature、Scenario、Binding の4種類の YAML ファイルだけである。紐づけマップは生成物、確認状態は計算値であり、手で編集しない。`apply` の入力ファイルは、これらを一括で宣言する一時的なファイルで、保存はしない。

すべての参照は不変の UID で行う。表示ID(`id`)は人が読むための識別子で、変更できる。表示IDは、`^[a-z0-9]+(-[a-z0-9]+)*$` に合い、予約語でないものに限る。UID は、26文字の大文字の ULID である。UID は、要素の種類をまたいで一意でなければならない。重複があれば、構造エラーとして拒否する。未知のフィールドは構造エラーとして拒否する。

ファイル名は表示IDで決まる。Requirement は `requirements/<id>.yml`、Feature は `features/<id>/feature.yml`、Scenario は `features/<feature-id>/<scenario-id>.yml` に置く。ファイル名(Feature ではディレクトリ名)が `id` と食い違えば、構造エラーとして拒否する。同じディレクトリに同じファイル名は置けないので、同じ種類の表示IDの重複は、この規則で防ぐ。

保存する 4 種類のファイルと紐づけマップは、プロジェクトルート直下の `.markharness/` に置く。以下のパス(`requirements/` など)は、`.markharness/` からの相対パスである。ただし、Binding の `targets` の `path` は、プロジェクトルートからの相対パスである。

`requirements/`、`features/`、`bindings/` が無ければ、読み込みの失敗として、終了コード2を返す。紐づけマップが無くても、読み込みの失敗にはしない。

## 予約語

次の予約語は、表示IDに使えない。使うと、構造エラーとして拒否する。Requirement、Feature、Scenario のすべてに適用する。

- `feature`: Feature のファイル名 `feature.yml` と衝突する。
- `con`、`prn`、`aux`、`nul`、`com0`〜`com9`、`lpt0`〜`lpt9`: Windows のデバイス名である。Windows では、拡張子を付けても、この名前のファイルを作れない。

表示ID全体が予約語と一致するときだけ拒否する。`feature-a` や `con-1` は使える。

## 文字コードと BOM

markharness が読む YAML(保存する4種類のファイルと、`apply` の入力ファイル)は、UTF-8 とする。

- ファイルの先頭にある BOM(`EF BB BF`)は、1回だけ読み飛ばす。BOM は YAML の値に入らないので、要求本文と機能仕様の fingerprint は、BOM の有無で変わらない。
- ファイルの先頭以外に BOM(U+FEFF)があれば、構造エラーとして拒否する。
- UTF-8 でない入力は、構造エラーとして拒否する。UTF-16・UTF-32 の BOM があるファイルと、UTF-8 として不正なバイト列を含むファイルが当たる。エラーには、UTF-8 ではないことを示す。
- markharness が書くファイルは、BOM なしの UTF-8 とする。
- 検証先ファイル(Binding の `targets`)は、この節の対象外とする。検証先の fingerprint は、`git add` が格納する形のバイト列から取り、正規化しないので、BOM の有無も変える。

## Requirement — `requirements/<id>.yml`

```yaml
uid: 01J8...                # 不変(ULID)。作成時に発行
id: retry-total-limit       # 表示ID
title: 再試行の総数の上限   # タイトル。確認の照合対象に含めない
status: accepted            # proposed | accepted | rejected
origin: https://github.com/.../issues/1905   # 出典(1つ)
statement: |                # 確認の照合対象
  --retry-total に達したら、以降の失敗シナリオは再試行しない。
unknowns:                   # 当時の資料で確定できない点
  - 閾値の比較が >= か >
```

必須のフィールドは、`uid`、`id`、`status`、`origin` と、`statement` または `source` のどちらか一方である。`statement` を書くときは、`title` も必須である。`unknowns` は省略できる。`statement` と `source` を両方書く、またはどちらも書かないときは、構造エラーとして拒否する。

StrictDoc の要求を正本として参照する場合は、`statement` と `title` を書かず、`source` で指す。`source` と `title` を両方書くと、構造エラーとして拒否する。

```yaml
uid: 01J8...
id: retry-total-limit
source:
  mid: 8c3f1e...            # StrictDoc の MID
status: accepted            # status・origin・unknowns はこのファイルで持つ
```

- 照合には、MID で特定した要求の STATEMENT の文字列値を使う。値は、`strictdoc export --formats json` の出力から取る。
- タイトルには、同じ要求の TITLE を使う。TITLE が無ければ、タイトルは無いものとして扱う。
- MID が見つからなければ、構造エラーとして拒否する。
- StrictDoc を実行できなければ、終了コード2にする。`source` を持つ要求が無ければ、StrictDoc は実行しない。
- StrictDoc 側の要求同士の親子関係は取り込まない。

## Feature — `features/<id>/feature.yml`

```yaml
uid: 01J8...
id: retry-failing-scenarios
title: 失敗シナリオの再試行
authored_by: human          # human | ai
description: |              # 機能仕様。確認の照合対象
  失敗したシナリオを --retry 回まで再実行し、--retry-total に達したら打ち切る。
satisfies: [01J8...]        # 満たす要求のUID(1件以上、多対多)
procedures:                 # 共通手順。Feature 内でのみ参照可、入れ子は禁止
  prepare-failing-project:
    - 常に失敗するシナリオを3つ用意する
reviewed:                   # review だけが書く
  by: alice
  description: 5d1a...      # 確認時の機能仕様の fingerprint
  requirements:             # 確認時の satisfies 集合と、各要求の statement の fingerprint
    01J8...: 9f2c...
  authored_by: human        # 確認時の authored_by
```

必須のフィールドは、`uid`、`id`、`title`、`authored_by`、`description`、`satisfies` である。`procedures` と `reviewed` は省略できる。`reviewed` が無い Feature は、確認されていない。

`satisfies` が空の Feature は、構造エラーとして拒否する。

## Scenario — `features/<feature-id>/<scenario-id>.yml`

```yaml
uid: 01J8...                # Binding の case_uid はこの値と同一
id: will-be-retried-matches
title: willBeRetried が実際の再試行と一致する
authored_by: ai             # human | ai
steps:                      # 手順の文字列、または use: による共通手順の参照
  - use: prepare-failing-project
  - cucumber --retry 1 --retry-total 2 --format message を実行する
results:
  - 各シナリオ最後の試行の TestCaseFinished は willBeRetried=false
reviewed:                   # review だけが書く
  by: bob
  case_revision: 3a1e...
  feature_uid: 01J8...      # 確認時に保証していた機能
  feature_description: 5d1a...   # 確認時のその機能の機能仕様の fingerprint
  authored_by: ai           # 確認時の authored_by
  binding:                  # 確認時の Binding。確認時に Binding が無ければ持たない
    mode: automated
    targets:
      - path: features/docs/cli/retry_failing_tests.feature
        keyword: "Report which attempts are retried"
        fingerprint: 7b0e...  # 確認時の検証先ファイル全体の fingerprint
```

- 所属する Feature は、置かれたディレクトリで決まる。`feature` フィールドは持たない。
- `steps` と `results` は1組だけ持つ。多段が必要なら Scenario を分ける。
- `steps` と `results` は、どちらも1件以上を必要とする。空のリスト、空または空白だけの文字列、参照先の名前が空の `use:` は、構造エラーとして拒否する。
- 未解決の `use:`(所属 Feature に共通手順が無い)は、構造エラーとして拒否する。

## Binding — `bindings/<case_uid>.yml`

```yaml
case_uid: 01J8...
mode: automated             # automated | manual
targets:                    # 複数可(単体テストと E2E など)
  - path: features/docs/cli/retry_failing_tests.feature   # プロジェクトルートからの相対。区切りは /
    keyword: "Report which attempts are retried"   # ファイル内に存在すること
```

- `mode: manual` は宣言だけで成立し、`targets` を持たない。持っていれば構造エラーとして拒否する。
- `mode: automated` は `targets` を1件以上必要とする。空なら構造エラーとして拒否する。
- `path` は、`/` 区切りの、プロジェクトルートからの相対パスで書く。正規化はしない。絶対パス、`\` を含むパス、`.` または `..` の要素を含むパス、`/` で終わるパスは、構造エラーとして拒否する。プロジェクトルートの外を指す `path` も同じである。
- `keyword` は、空でない文字列とする。同じ Binding に、同じ `path` と `keyword` の組を2回書くと、構造エラーとして拒否する。
- `keyword` は文字列の存在確認だけに使う。テストの言語には依存しない。検証先の fingerprint を取るときと同じ、`git add` が格納する形のバイト列の中で、大文字と小文字を区別する部分一致で照合する。
- 検証先は、通常のファイル1つである。ディレクトリとシンボリックリンクは、`bind` が拒否する。複数のファイルは、`targets` を複数書いて表す。
- Binding は検証手段の宣言であり、実行実績や人の確認状態を表さない。
- 対応する Scenario が無い Binding は、構造エラーとして拒否する。
- ファイル名の `<case_uid>` と、中の `case_uid` が食い違えば、構造エラーとして拒否する。

## 紐づけマップ — `trace-map.md`

要求から検証先までの紐づけを、1ファイルで読むための Markdown である。`map`、`apply`、`bind` が生成する。手で編集しない。見出しと固定の文は英語で書く。

次は例である。人が読むための出力なので、形は約束しない。機械が読むときは、`status --json` を使う。

```markdown
# Trace map

Generated by `markharness map`. Do not edit.

Paths of requirements, features and scenarios are relative to `.markharness/`. Paths of test files are relative to the project root.

- Requirement: `requirements/<requirement-id>.yml`. If it has `source.mid`, its text is in the StrictDoc (`.sdoc`) requirement with that MID.
- Feature: `features/<feature-id>/feature.yml`
- Scenario: `features/<feature-id>/<scenario-id>.yml`. `use: <name>` refers to `procedures` in the `feature.yml` of the same directory.
- `reviewed` is the review record. Skip it when reading for content. Run `markharness status` for the review state.

## Requirements

- retry-total-limit: 再試行の総数の上限 (accepted, https://github.com/.../issues/1905)
  - retry-failing-scenarios
- retry-report: 再試行の報告 (proposed, https://github.com/.../issues/1910)
  - (no feature)
- 01J8... (requirement not found)
  - retry-summary

## Features

### retry-failing-scenarios: 失敗シナリオの再試行

- keeps-order: 順序を保つ
  - (no binding)
- stops-at-total-limit: 上限に達したら打ち切る
  - manual
- will-be-retried-matches: willBeRetried が実際の再試行と一致する
  - features/docs/cli/retry_failing_tests.feature: Report which attempts are retried

### retry-summary: 再試行の集計

- (no scenario)
```

- 要求、Feature、Scenario は、それぞれ表示IDの順に並べる。存在しない要求への参照は、要求の最後に、UID の順に並べる。検証先は、Binding の `targets` の順に並べる。
- タイトルが無い要求は、表示IDだけを出す。

## apply の入力ファイル

`apply <file>` に渡す。Requirement、Feature、Scenario の作成・更新・移動・削除を、一括で宣言する。Binding は書けない(`bind` で宣言する)。

```yaml
requirements:
  - id: retry-total-limit            # uid が無ければ新規作成
    title: 再試行の総数の上限
    status: accepted
    origin: https://github.com/.../issues/1905
    statement: |
      --retry-total に達したら、以降の失敗シナリオは再試行しない。
  - id: retry-count-limit            # statement と title の代わりに source を書くこともできる
    status: accepted
    origin: https://github.com/.../issues/1906
    source:
      mid: 8c3f1e...
features:
  - uid: 01J8...                     # uid があれば既存の Feature を更新
    description: |
      失敗したシナリオを --retry 回まで再実行し、--retry-total に達したら打ち切る。
    satisfies: [retry-total-limit]   # 要求のUID、または表示ID
    scenarios:                       # この Feature に所属する Scenario
      - id: will-be-retried-matches
        title: willBeRetried が実際の再試行と一致する
        authored_by: ai
        steps:
          - cucumber --retry 1 --retry-total 2 --format message を実行する
        results:
          - 各シナリオ最後の試行の TestCaseFinished は willBeRetried=false
remove: [01J8...]                    # 削除する要素の UID
```

- `uid` が無い要素は新規作成とする。保存形式の必須フィールドをすべて書く。UID は `apply` が発行し、結果に出力する。
- `statement` と `source` を、同じ Requirement に両方書くと、構造エラーとして拒否する。
- 既存の Requirement の本文を、`statement` から `source` へ、またはその逆へ切り替えることはできない。切り替える入力は、構造エラーとして拒否する。切り替えたいときは、`remove` で消してから新しく作る。
- `uid` がある要素は、UID で既存の要素と照合し、書いたフィールドだけを更新する。書かなかったフィールドは、既存の値を保つ。リストやマップのフィールドは、書いたもので全体を置き換える。
- `uid` と `remove` の UID が、既存の要素のどれにも当たらなければ、構造エラーとして拒否する。
- 同じ UID を、`remove` と宣言の両方に書く、または `remove` に2回書くと、構造エラーとして拒否する。
- `id` を変えると rename、別の Feature の `scenarios` に書くと移動になる。どちらも、旧パスの削除と新パスへの書き出しになり、結果に旧パスを出力する。UID、Binding、`reviewed` は変わらない。Feature の `id` を変えると、配下の Scenario も新しいディレクトリへ移る。
- `satisfies` の要素は、要求の UID、または表示IDで書く。表示IDは、同じ入力ファイルで宣言した要求も指せる。保存するときは UID にする。
- `satisfies` に書いた要求は、UID でも表示IDでも、反映後の要求のどれにも当たらなければ、構造エラーとして拒否する。反映後とは、同じ入力ファイルの宣言と `remove` を反映した状態である。
- `remove` で要求だけを削除し、その要求を指す `satisfies` が Feature に残るときは、拒否しない。`status` が `dangling` と判定する。`satisfies` を書かない Feature の更新は、保存済みの `satisfies` を確かめない。
- Feature の rename と削除で、`features/<id>/` が空になったときは、そのディレクトリも削除する。`feature.yml` 以外のファイルがあれば、ディレクトリを残す。
- Feature を `remove` するとき、反映後に配下の Scenario が残っていれば、構造エラーとして拒否する。反映後とは、同じ入力ファイルの移動と `remove` を反映した状態である。残さず削除するには、配下の Scenario の UID も `remove` に書く。別の Feature へ移す Scenario は、残っていないものとして扱う。
- 入力に書かなかった要素は、変更しない。削除するのは `remove` に書いた要素だけである。Scenario を削除すると、その Binding も削除する。
- `reviewed` は書けない。書いてあれば、構造エラーとして拒否する。
- 未知のキーは、構造エラーとして拒否する。

## status --json の出力

`status --json` は、1つの JSON の値を、標準出力に出す。要求、Feature、Scenario を、判定状態の有無にかかわらず、すべて出す。テキストの出力の絞り込みと集計は、適用しない。

```json
{
  "format_version": 0,
  "requirements": [
    {
      "path": ".markharness/requirements/retry-total-limit.yml",
      "uid": "01J8...",
      "id": "retry-total-limit",
      "title": "再試行の総数の上限",
      "status": "accepted",
      "origin": "https://github.com/.../issues/1905",
      "source": null,
      "statement": "--retry-total に達したら、以降の失敗シナリオは再試行しない。\n",
      "unknowns": ["閾値の比較が >= か >"],
      "states": [{ "state": "accepted_with_unknowns" }]
    }
  ],
  "features": [
    {
      "path": ".markharness/features/retry-failing-scenarios/feature.yml",
      "uid": "01J8...",
      "id": "retry-failing-scenarios",
      "title": "失敗シナリオの再試行",
      "authored_by": "human",
      "description": "失敗したシナリオを --retry 回まで再実行し、--retry-total に達したら打ち切る。\n",
      "satisfies": ["01J8..."],
      "procedures": { "prepare-failing-project": ["常に失敗するシナリオを3つ用意する"] },
      "reviewed": {
        "by": "alice",
        "description": "5d1a...",
        "requirements": { "01J8...": "9f2c..." },
        "authored_by": "human"
      },
      "current": {
        "description": "5d1a...",
        "requirements": { "01J8...": "77b0..." },
        "authored_by": "human"
      },
      "states": [{ "state": "suspect", "requirement": "01J8..." }]
    }
  ],
  "scenarios": [
    {
      "path": ".markharness/features/retry-failing-scenarios/will-be-retried-matches.yml",
      "uid": "01J8...",
      "id": "will-be-retried-matches",
      "title": "willBeRetried が実際の再試行と一致する",
      "authored_by": "ai",
      "feature": "01J8...",
      "steps": [
        { "use": "prepare-failing-project" },
        "cucumber --retry 1 --retry-total 2 --format message を実行する"
      ],
      "results": ["各シナリオ最後の試行の TestCaseFinished は willBeRetried=false"],
      "reviewed": null,
      "expanded_steps": [
        { "text": "常に失敗するシナリオを3つ用意する", "procedure": "prepare-failing-project" },
        { "text": "cucumber --retry 1 --retry-total 2 --format message を実行する", "procedure": null }
      ],
      "current": {
        "case_revision": "3a1e...",
        "feature_uid": "01J8...",
        "feature_description": "5d1a...",
        "authored_by": "ai",
        "binding": {
          "mode": "automated",
          "targets": [
            {
              "path": "features/docs/cli/retry_failing_tests.feature",
              "keyword": "Report which attempts are retried",
              "fingerprint": "7b0e..."
            }
          ]
        }
      },
      "binding": {
        "path": ".markharness/bindings/01J8....yml",
        "case_uid": "01J8...",
        "mode": "automated",
        "targets": [
          {
            "path": "features/docs/cli/retry_failing_tests.feature",
            "keyword": "Report which attempts are retried"
          }
        ]
      },
      "states": [
        { "state": "unreviewed", "reason": "not_reviewed", "path": null, "reviewed": null, "now": null },
        {
          "state": "binding_stale",
          "path": "features/docs/cli/retry_failing_tests.feature",
          "keyword": "Report which attempts are retried",
          "reason": "keyword_not_found"
        }
      ]
    }
  ]
}
```

### 全体

- 最上位は、`format_version` と、`requirements`、`features`、`scenarios` の3つの配列を持つオブジェクトである。
- 各配列は、要素の `path` の順に並べる。
- `path` は、要素を保存したファイルの、プロジェクトルートからの相対パスである。区切りは `/` とする。Binding の `targets` の `path` と、同じ基準である。
- キーは、保存するファイルの項目名と同じにする。
- 値が無い項目は、キーを省かず、`null` にする。省略できるリストとマップは、空のリストとマップにする。
- 整形(インデントと改行)は、約束しない。

### 形の版

`format_version` は、出力の形の版を表す整数である。値は `0` である。`0` は、形を約束しない。

読む側は、未知のキーを無視し、知らない `format_version` の出力を拒否すること。markharness は、`format_version` を変えずに、キーを足すことがある。

### 要素の項目

要素は、保存したファイルの項目をすべて持ち、次の項目を足す。

| 要素        | 足す項目         | 値                                                                                                                                      |
| ----------- | ---------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| すべて      | `path`           | 上の「全体」を参照                                                                                                                      |
| すべて      | `states`         | 判定状態の配列。下の「判定状態」を参照                                                                                                  |
| Requirement | `statement`      | 照合に使う本文。`source` を持つ要求では、MID で引いた STATEMENT である。`statement` を持つ要求では、ファイルの値と同じである              |
| Requirement | `title`          | タイトル。`source` を持つ要求では、MID で引いた TITLE で、TITLE が無ければ `null` である。`statement` を持つ要求では、ファイルの値と同じである |
| Feature     | `current`        | `reviewed` から `by` を除いた形の、現在の値。`requirements` は、現在の `satisfies` の要求ごとの fingerprint で、存在しない要求の値は `null` である |
| Scenario    | `feature`        | 所属する Feature の UID                                                                                                                 |
| Scenario    | `expanded_steps` | 共通手順を展開した手順の配列。各手順は、文(`text`)と、共通手順から来たときはその名前(`procedure`)を持つ。来ていなければ `null` である |
| Scenario    | `current`        | `reviewed` から `by` を除いた形の、現在の値。`case_revision` は、`expanded_steps` の文と `results` から計算する。`binding` は、現在の Binding の `mode` と、検証先ごとの `path`、`keyword`、現在の検証先ファイルの fingerprint である。通常のファイルとして存在しない検証先の fingerprint は `null` である。Binding が無ければ、`binding` は `null` である |
| Scenario    | `binding`        | Binding ファイルの項目と、その `path`。Binding が無ければ `null` である                                                                  |

- Requirement の `statement` と `source` は、両方とも出す。ファイルに無いほうは、`source` なら `null` になり、`statement` なら上の値になる。
- Scenario の `steps` は、ファイルのまま(展開前)出す。文の手順は文字列、共通手順の参照は `{"use": <名前>}` である。
- 要求、Feature、検証先の fingerprint の規則は、確認記録(`reviewed`)と同じである。

### 判定状態

各要素の `states` は、判定状態のオブジェクトの配列である。オブジェクトは、状態名(`state`)と、状態ごとに決まった項目を持つ。1つの原因に、1つのオブジェクトを出す。たとえば、2つの要求が変わった Feature には、`suspect` を2つ出す。

| 要素        | `state`                  | 項目                                                                                                |
| ----------- | ------------------------ | --------------------------------------------------------------------------------------------------- |
| Requirement | `unsatisfied`            | なし                                                                                                |
| Requirement | `accepted_with_unknowns` | なし                                                                                                |
| Feature     | `unreviewed`             | なし                                                                                                |
| Feature     | `suspect`                | `requirement`: 本文が確認時と違う要求の UID                                                         |
| Feature     | `dangling`               | `requirement`: `rejected` の要求、または存在しない要求の UID                                        |
| Feature     | `unguaranteed`           | `reason`: `no_scenario`(Scenario が無い)、または `undeclared`(検証手段の宣言が無い Scenario がある) |
|             |                          | `scenario`: `reason` が `undeclared` のとき、宣言が無い Scenario の UID。それ以外は `null`          |
| Scenario    | `unreviewed`             | `reason`: 確認時と違う項目。下の「Scenario の unreviewed の理由」を参照                              |
|             |                          | `path`: `reason` が `content` のとき、内容が違う検証先の `path`。それ以外は `null`                  |
|             |                          | `reviewed`、`now`: `reason` が `verification` のとき、確認時と現在の検証手段の種別。それ以外は `null` |
| Scenario    | `suspect`                | なし                                                                                                |
| Scenario    | `binding_stale`          | `path`、`keyword`: 検証先                                                                           |
|             |                          | `reason`: `not_regular_file`、`keyword_not_found` のどちらか                                        |

- `dangling` の `requirement` が `requirements` に無いとき、その要求は存在しない。
- `accepted_with_unknowns` は参考情報だが、同じ配列に出す。`--fail-on` には指定できない。
- `states` は、表の順に並べる。同じ状態のオブジェクトは、`requirement` または `scenario` の UID の順、検証先は Binding の `targets` の順に並べる。Scenario の `unreviewed` は、下の表の `reason` の順に並べ、`content` どうしは Binding の `targets` の順に並べる。
- `binding_stale` の `reason` は、検証先ごとに1つで、テキストの出力と同じ順に優先する。

Scenario の `unreviewed` の `reason` は、次のどれかである。確認したことがないときは、`not_reviewed` を1つだけ出す。それ以外は、確認時と違う項目ごとに1つ出す。

| `reason`        | 意味                                                                                          |
| --------------- | --------------------------------------------------------------------------------------------- |
| `not_reviewed`  | 確認したことがない                                                                            |
| `case_revision` | 展開後の手順か `results` が、確認時と違う                                                     |
| `feature`       | 所属する Feature が、確認時と違う                                                             |
| `authored_by`   | `authored_by` が、確認時と違う                                                                |
| `verification`  | 検証手段の種別が、確認時と違う。種別は `undeclared`(Binding が無い)、`manual`、`automated` のどれか |
| `targets`       | 検証先の `path` と `keyword` の組の集合が、確認時と違う                                       |
| `content`       | 検証先ファイルの fingerprint が、確認時と違う                                                 |

### 構造エラーのとき

保存されたファイルに構造エラーがあるときは、要素を出さず、次の形だけを出す。終了コードは1である。MID が見つからない場合も、同じである。

```json
{
  "format_version": 0,
  "errors": [{ "path": ".markharness/requirements/retry-total-limit.yml", "message": "..." }]
}
```

- `format_version` は、構造エラーが無いときと同じである。
- `path` は、要素の `path` と同じ形である。
- 配列は、`path` の順に並べる。
- 終了コード2で終わるとき(StrictDoc を実行できないなど)は、標準出力に何も出さず、標準エラーに理由を出す。
