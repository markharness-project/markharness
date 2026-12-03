# 受け入れテスト仕様(MVP)

MVP のリリース判定に使う受け入れ条件。MVP が終わったら、ふるまいの確認ケースを Scenario と Binding に移し(自動化できないものは `mode: manual`)、本書は削除する。このとき、Developer Guide の「MVP のあいだ」の小節も削除する。

AC-031 は欠番である(範囲外のケースのため削除した)。

| # | 条件 | 期待結果 | 観点 |
| --- | --- | --- | --- |
| AC-001 | 要求の本文を変更 | 満たすFeatureが `suspect` になり、Scenarioは変化しないこと。 |  |
| AC-002 | 要求変更の後、機能仕様を変えずにFeatureをreview | 判定なしになること。 |  |
| AC-003 | 要求変更の後、機能仕様を直す(Featureのreviewの前後を問わない) | 配下のScenarioが `suspect` になること。 |  |
| AC-004 | 要求本文の連続空白を変更("A  B" → "A B") | 満たすFeatureが `suspect` になること。 | fingerprint |
| AC-005 | 検証先ファイルの連続空白を変更("A  B" → "A B") | テストデータや期待値の文字列を含め、 `binding_stale` になること。 | fingerprint, binding |
| AC-006 | 要求本文・機能仕様の改行コードだけ変更(CRLF ↔ LF) | 判定なしになること。 | fingerprint |
| AC-007 | 検証先ファイルの格納内容の改行コードだけ変更(CRLF ↔ LF) | `binding_stale` になること。 | fingerprint, binding |
| AC-008 | 作業ツリーだけがcore.autocrlfでCRLFになる | 格納された内容でハッシュするため、判定なしになること。 | fingerprint, binding |
| AC-009 | 並行PRが同じ要求の本文を別々に変更しマージ | 他方の本文で確認したFeatureが `suspect` になること。 |  |
| AC-010 | Scenarioの手順・期待結果を変更 | そのScenarioが `unreviewed` になること。 | scenario |
| AC-011 | Scenarioの表示IDだけrename | 判定なしになること。 | scenario |
| AC-012 | Featureの表示IDだけrename | 判定なしになり、配下Scenarioの確認とBindingも維持されること。 | feature |
| AC-013 | Scenarioを別Featureへ移動(機能仕様も展開結果も同じ) | 所属FeatureのUIDが変わるため、 `unreviewed` になること。 | scenario |
| AC-014 | Scenarioを別Featureへ移動(機能仕様が異なる) | `unreviewed` と `suspect` になること。 | scenario |
| AC-015 | Scenarioを別Featureへ移動(参照先の手順が無い) | `apply` が失敗し、何も書き込まないこと。 | scenario, structure-error |
| AC-016 | 共通手順を変更 | 参照するScenarioだけが `unreviewed` になること。 | scenario |
| AC-017 | Featureのsatisfiesから1件を解除(残り1件以上) | Featureが `unreviewed` になり、 `review` まで残ること。 | feature |
| AC-018 | Featureのsatisfiesを空にする | `apply` と `build` が構造エラーで拒否すること。 | feature, structure-error |
| AC-019 | 要求を削除し、satisfiesを残す | Featureが `dangling` になること。 | requirement |
| AC-020 | 要求を削除し、存続するFeatureから参照も外す | Featureが `unreviewed` になり、 `review` まで残ること。 | requirement |
| AC-021 | 要求と関連Featureをすべて削除 | 判定なしになること。この削除はPR差分と責任者のapproveで確認する。 | requirement |
| AC-022 | acceptedなのに満たす機能が無い | `unsatisfied` になり、CIが停止すること。 | requirement |
| AC-023 | 要求を満たす機能にScenarioが無い | `unguaranteed` になり、CIが停止すること。 | feature |
| AC-024 | Bindingを宣言していないScenarioがある | 所属Featureが `unguaranteed` になり、CIが停止すること。 | binding |
| AC-025 | mode: manualを宣言(targetsなし) | 判定なしになること。 | binding |
| AC-026 | mode: automatedでtargetsが空 | `bind` と `build` が構造エラーで拒否すること。 | binding, structure-error |
| AC-027 | 不明点を残したままacceptedにする | 参考情報 `accepted_with_unknowns` が表示されること。 | requirement |
| AC-028 | AIが期待結果を弱めて自分で確認 | 判定状態は消えるが、 `reviewed` の差分が責任者のapproveの対象になること。 | ai, review |
| AC-029 | 検証先テストの該当箇所を削除 | Gherkinのシナリオ、RSpecの it ブロックなどを削除した場合に `binding_stale` になること。 | binding |
| AC-030 | リリースのタグをまたぐ | 確認が残ること。 | review |
| AC-032 | #1910の実差分を適用 | 変更前から `retry_failing_tests.feature` を既存キーワード `Fails-once` でBindingしておき、#1910 の実差分を適用すると、 `bind --refresh` まで `binding_stale` になること。 | binding |
| AC-033 | 確認操作数の計測 | 性質の異なる実PR3件(機能追加・リファクタリング・要求削除)で、PRあたりの確認操作数を計測すること。負担が現実的でなければ設計を見直す。 |  |
| AC-034 | FeatureまたはScenarioの `authored_by` を `ai` から `human` に書き換え | `unreviewed` になること。 | ai, review |
| AC-035 | `remove` でScenarioを削除 | そのBindingも削除され、 `build` がTestCaseの生成物を削除し、 `build --check` が差分として検出すること。 | scenario, binding |
| AC-036 | 対応するScenarioが無いBindingがある | `apply` と `build` が構造エラーで拒否し、 `status` が終了コード1を返すこと。 | binding, structure-error |
| AC-037 | 表示IDが重複、または書式に反する | `apply` と `build` が構造エラーで拒否すること。 | structure-error |
| AC-038 | 要求だけ変更して `review --all-suspect` | 満たすFeatureの `suspect` が消えること。 | review |
| AC-039 | コミット前の検証先ファイルに `bind` し、そのままコミット | コミット後も `binding_stale` にならないこと。作業ツリーだけが `core.autocrlf` でCRLFになっても同じであること。 | fingerprint, binding |
| AC-040 | 手編集で構造エラーを作り、 `status` を実行 | 構造エラーを報告し、終了コード1を返すこと。 | structure-error |
| AC-041 | `apply` の入力に `reviewed` を書く | 構造エラーで拒否し、何も書き込まないこと。 | structure-error, review |
| AC-042 | `mode: manual` に `targets` を持たせる | `bind` と `build` が構造エラーで拒否すること。 | binding, structure-error |
| AC-043 | `--target` のキーワードに `#` を含む | 最初の `#` で、パスとキーワードに分けて宣言されること。 | binding |
| AC-044 | `apply` の入力ファイルの先頭に、UTF-8 の BOM を付ける | BOM を読み飛ばし、BOM が無い場合と同じ結果になること。 | encoding |
| AC-045 | 保存した YAML の先頭に、BOM だけを付ける | 要求本文と機能仕様の fingerprint が変わらず、判定なしになること。 | fingerprint, encoding |
| AC-046 | 入力ファイルが UTF-16(BOM つき)、または UTF-8 として不正なバイト列を含む | UTF-8 ではないことを示す構造エラーで拒否すること。 | structure-error, encoding |
| AC-047 | ファイルの先頭以外に BOM(U+FEFF)がある | 構造エラーで拒否すること。 | structure-error, encoding |
| AC-048 | BOM つきの入力に `apply` を実行する | 書き出したファイルに BOM が付かないこと。 | encoding |
| AC-049 | 検証先ファイルの先頭に、BOM だけを付ける | Binding の fingerprint が変わり、`binding_stale` になること。 | fingerprint, binding, encoding |
