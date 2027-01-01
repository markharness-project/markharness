# CHANGELOG

markharness の変更の記録。書き方は [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/) に従い、版は [Semantic Versioning 2.0.0](https://semver.org/) に従う。0.x の間の番号の上げ方と、記録の約束は、Developer Guide の「版の付け方」に書く。

## [Unreleased]

## [0.3.0] - 2027-01-01

### Added

- `map`: 要求から検証先までの紐づけを1ファイルで読める紐づけマップ `.markharness/trace-map.md` を生成する。`--check` は、書き込まずに差分を検出する。`apply` と `bind` も、紐づけマップを更新する。`init` は、空の紐づけマップを作る。
- `status --json`: 要求に `title` を出す。

### Changed

- **破壊的変更** Requirement: `statement` を持つ要求に、`title` を必須にする。既存の `requirements/<id>.yml` に `title` を書き足す。`apply` の入力で `statement` を持つ要求を新しく作るときも、`title` を書く。`source` を持つ要求は、StrictDoc の TITLE を使うので、書き足さない。

### Removed

- **破壊的変更** `build` と TestCase を廃止する。`.markharness/generated/` を削除し、`markharness map` を実行して、`.markharness/trace-map.md` をコミットする。CI の `build --check` は、`map --check` に替える。展開後の手順は、`status --json` の `expanded_steps` から読む。

## [0.2.2] - 2026-12-28

### Added

- `gui`: 別の実行ファイル `markharness-gui` を、同じディレクトリ、`PATH` の順に探して起動する。引数はすべて渡し、終了コードはそのまま返す。環境変数 `MARKHARNESS_BIN` に、自分の実行ファイルのパスを入れる。見つからない、または起動できないときは、終了コード2を返す。

## [0.2.1] - 2026-12-24

### Added

- `status --json`: 出力の最上位に、形の版 `format_version` を出す。構造エラーのときも出す。値は `0` で、形を約束しないことを示す。

## [0.2.0] - 2026-12-20

最初のリリース。

### Added

- 要求・機能・Scenario・Binding を `.markharness/` に保存し、人の確認の記録とともに保つ。
- `init`: `.markharness/` を作る。`config.yml` の `schema_version` は 1 である。
- `apply <file>`: 入力ファイルの宣言どおりに、要求・機能・Scenario を作成・更新・削除する。
- `review`: 機能と Scenario を確認したことを記録する。`--all-unreviewed`、`--all-suspect`、`--by` を持つ。
- `bind`: Scenario の検証手段(`--mode automated` と `--target`、または `--mode manual`)を宣言する。
- `build`: Scenario ごとに TestCase を生成する。`--check` は、書き込まずに差分を検出する。
- `status`: 判定状態を一覧する。判定状態は `unsatisfied`、`dangling`、`unreviewed`、`suspect`、`unguaranteed`、`binding_stale` と、参考情報の `accepted_with_unknowns` である。`--fail-on` は、指定した状態があれば終了コード1を返す。`--json` は、すべての要素と判定状態を JSON で出す。
- 終了コードは、0(成功)、1(検証エラー、または `--fail-on` の状態がある)、2(入力不正)である。
- 対応する StrictDoc の版は 0.30.1 である。
