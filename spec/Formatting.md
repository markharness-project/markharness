# 書式設定仕様

markharness が扱う入力ファイルの書式を定める。保存するのは、Requirement、Feature、Scenario、Binding の4種類の YAML ファイルだけである。TestCase は生成物、確認状態は計算値であり、手で編集しない。

すべての参照は不変の UID で行う。表示ID(`id`)は人が読むための識別子で、変更できる。未知のフィールドは構造エラーとして拒否する。

## Requirement — `requirements/<id>.yml`

```yaml
uid: 01J8...                # 不変(ULID)。作成時に発行
id: retry-total-limit       # 表示ID
status: accepted            # proposed | accepted | rejected
origin: https://github.com/.../issues/1905   # 出典(1つ)
statement: |                # 確認の照合対象
  --retry-total に達したら、以降の失敗シナリオは再試行しない。
unknowns:                   # 当時の資料で確定できない点
  - 閾値の比較が >= か >
```

StrictDoc の要求を正本として参照する場合は、`statement` を書かず、`source` で指す。

```yaml
uid: 01J8...
id: retry-total-limit
source:
  strictdoc: docs/requirements.sdoc   # .sdoc ファイルのパス
  mid: 8c3f1e...            # StrictDoc の MID
status: accepted            # status・origin・unknowns はこのファイルで持つ
```

- 照合には、MID で特定した要求の STATEMENT の文字列値を使う。
- MID が `.sdoc` に見つからなければ、`build` がエラーにする。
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
```

`satisfies` が空の Feature は、構造エラーとして拒否する。

## Scenario — `features/<feature-id>/<scenario-id>.yml`

```yaml
uid: 01J8...                # TestCase の case_uid はこの値と同一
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
```

- 所属する Feature は、置かれたディレクトリで決まる。`feature` フィールドは持たない。
- `steps` と `results` は1組だけ持つ。多段が必要なら Scenario を分ける。
- 未解決の `use:`(所属 Feature に共通手順が無い)は、構造エラーとして拒否する。

## Binding — `bindings/<case_uid>.yml`

```yaml
case_uid: 01J8...
mode: automated             # automated | manual
targets:                    # 複数可(単体テストと E2E など)
  - path: features/docs/cli/retry_failing_tests.feature
    keyword: "Report which attempts are retried"   # ファイル内に存在すること
    fingerprint: 7b0e...    # ファイル全体から取る
```

- `mode: manual` は宣言だけで成立し、`targets` は不要である。
- `mode: automated` は `targets` を1件以上必要とする。空なら構造エラーとして拒否する。
- `keyword` は文字列の存在確認だけに使う。テストの言語には依存しない。
- Binding は検証手段の宣言であり、実行実績や人の確認状態を表さない。
