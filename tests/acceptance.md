# 受け入れテスト仕様(MVP)

MVP のリリース判定に使う受け入れ条件。

MVP は、1人の開発者が、空のリポジトリから最初の PR まで、要求 → 機能の層を人の確認付きで一周できる範囲である。具体的には、`init`、`apply`(Requirement と Feature)、`status`、Feature の `review` を指す。Scenario、Binding、`bind`、`build` は含めない。

- 「段階」が「MVP」の AC を、MVP のリリース判定に使う。
- 「段階」が「後」の AC は、MVP のあとに実装するふるまいを示す。MVP の判定には使わない。
- MVP が終わったら、すべての AC を Scenario に移す(自動化できないものは `mode: manual`)。「後」の AC は、実装が無いので Binding を持たず、`unguaranteed` と表示される。そのうえで、本書を削除する。このとき、Developer Guide の「MVP のあいだ」の小節も削除する。

AC-031 は欠番である(範囲外のケースのため削除した)。AC-065 も欠番である(Scenario を `apply` で書けるようになり、`scenarios` を拒否する条件が成り立たなくなったため削除した)。

| # | 条件 | 期待結果 | 観点 | 段階 |
| --- | --- | --- | --- | --- |
| AC-001 | 要求の本文を変更 | 満たすFeatureが `suspect` になること。 |  | MVP |
| AC-002 | 要求変更の後、機能仕様を変えずにFeatureをreview | 判定なしになること。 |  | MVP |
| AC-003 | 要求変更の後、機能仕様を直す(Featureのreviewの前後を問わない) | 配下のScenarioが `suspect` になること。 |  | 後 |
| AC-004 | 要求本文の連続空白を変更("A  B" → "A B") | 満たすFeatureが `suspect` になること。 | fingerprint | MVP |
| AC-005 | 検証先ファイルの連続空白を変更("A  B" → "A B") | テストデータや期待値の文字列を含め、 `binding_stale` になること。 | fingerprint, binding | 後 |
| AC-006 | 要求本文・機能仕様の改行コードだけ変更(CRLF ↔ LF) | 判定なしになること。 | fingerprint | MVP |
| AC-007 | 検証先ファイルの格納内容の改行コードだけ変更(CRLF ↔ LF) | `binding_stale` になること。 | fingerprint, binding | 後 |
| AC-008 | 作業ツリーだけがcore.autocrlfでCRLFになる | 格納された内容でハッシュするため、判定なしになること。 | fingerprint, binding | 後 |
| AC-009 | 並行PRが同じ要求の本文を別々に変更しマージ | 他方の本文で確認したFeatureが `suspect` になること。 |  | MVP |
| AC-010 | Scenarioの手順・期待結果を変更 | そのScenarioが `unreviewed` になること。 | scenario | 後 |
| AC-011 | Scenarioの表示IDだけrename | 判定なしになること。 | scenario | 後 |
| AC-012 | Featureの表示IDだけrename | 判定なしになること。 | feature | MVP |
| AC-013 | Scenarioを別Featureへ移動(機能仕様も展開結果も同じ) | 所属FeatureのUIDが変わるため、 `unreviewed` になること。 | scenario | 後 |
| AC-014 | Scenarioを別Featureへ移動(機能仕様が異なる) | `unreviewed` と `suspect` になること。 | scenario | 後 |
| AC-015 | Scenarioを別Featureへ移動(参照先の手順が無い) | `apply` が失敗し、何も書き込まないこと。 | scenario, structure-error | 後 |
| AC-016 | 共通手順を変更 | 参照するScenarioだけが `unreviewed` になること。 | scenario | 後 |
| AC-017 | Featureのsatisfiesから1件を解除(残り1件以上) | Featureが `unreviewed` になり、 `review` まで残ること。 | feature | MVP |
| AC-018 | Featureのsatisfiesを空にする | `status` が構造エラーを報告し、終了コード1を返すこと。 | feature, structure-error | MVP |
| AC-019 | 要求を削除し、satisfiesを残す | Featureが `dangling` になること。 | requirement | MVP |
| AC-020 | 要求を削除し、存続するFeatureから参照も外す | Featureが `unreviewed` になり、 `review` まで残ること。 | requirement | MVP |
| AC-021 | 要求と関連Featureをすべて削除 | 判定なしになること。この削除はPR差分と責任者の承認で確認する。 | requirement | MVP |
| AC-022 | acceptedなのに満たす機能が無い | `unsatisfied` になり、CIが停止すること。 | requirement | MVP |
| AC-023 | 要求を満たす機能にScenarioが無い | `unguaranteed` になり、CIが停止すること。 | feature | 後 |
| AC-024 | Bindingを宣言していないScenarioがある | 所属Featureが `unguaranteed` になり、CIが停止すること。 | binding | 後 |
| AC-025 | mode: manualを宣言(targetsなし) | 判定なしになること。 | binding | 後 |
| AC-026 | mode: automatedでtargetsが空(保存済みのファイル)、または `bind --mode automated` で `--target` が無い | `build` が構造エラーで拒否すること。 `bind` は何も書かず、終了コード2で拒否すること。 | binding, structure-error | 後 |
| AC-027 | 不明点を残したままacceptedにする | 参考情報 `accepted_with_unknowns` が表示されること。 | requirement | MVP |
| AC-028 | AIが期待結果を弱めて自分で確認 | 判定状態は消えるが、 `reviewed` の差分が責任者の承認の対象になること。 | ai, review | 後 |
| AC-029 | 検証先テストの該当箇所を削除 | Gherkinのシナリオ、RSpecの it ブロックなどを削除した場合に `binding_stale` になること。 | binding | 後 |
| AC-030 | リリースのタグをまたぐ | 確認が残ること。 | review | MVP |
| AC-032 | #1910の実差分を適用 | 変更前から `retry_failing_tests.feature` を既存キーワード `Fails-once` でBindingしておき、#1910 の実差分を適用すると、 `bind --refresh` まで `binding_stale` になること。 | binding | 後 |
| AC-033 | 確認操作数の計測 | 性質の異なる実PR3件(機能追加・リファクタリング・要求削除)で、PRあたりのFeatureの確認操作数を計測すること。負担が現実的でなければ設計を見直す。 |  | MVP |
| AC-034 | Featureの `authored_by` を `ai` から `human` に書き換え | `unreviewed` になること。 | ai, review | MVP |
| AC-035 | `remove` でScenarioを削除 | そのBindingも削除され、 `build` がTestCaseの生成物を削除し、 `build --check` が差分として検出すること。 | scenario, binding | 後 |
| AC-036 | 対応するScenarioが無いBindingがある | `apply` と `build` が構造エラーで拒否し、 `status` が終了コード1を返すこと。 | binding, structure-error | 後 |
| AC-037 | Requirement・Featureの表示IDが、書式に反する、またはファイル名(Featureではディレクトリ名)と食い違う | `status` が構造エラーを報告し、終了コード1を返すこと。 | structure-error | MVP |
| AC-038 | 要求だけ変更して `review --all-suspect` | 満たすFeatureの `suspect` が消えること。 | review | MVP |
| AC-039 | コミット前の検証先ファイルに `bind` し、そのままコミット | コミット後も `binding_stale` にならないこと。作業ツリーだけが `core.autocrlf` でCRLFになっても同じであること。 | fingerprint, binding | 後 |
| AC-040 | 手編集で構造エラーを作り、 `status` を実行 | 構造エラーを報告し、終了コード1を返すこと。 | structure-error | MVP |
| AC-041 | `apply` の入力に `reviewed` を書く | 構造エラーで拒否し、何も書き込まないこと。 | structure-error, review | MVP |
| AC-042 | `mode: manual` に `targets` を持たせる(保存済みのファイル)、または `bind --mode manual` に `--target` を付ける | `build` が構造エラーで拒否すること。 `bind` は何も書かず、終了コード2で拒否すること。 | binding, structure-error | 後 |
| AC-043 | `--target` のキーワードに `#` を含む | 最初の `#` で、パスとキーワードに分けて宣言されること。 | binding | 後 |
| AC-044 | `apply` の入力ファイルの先頭に、UTF-8 の BOM を付ける | BOM を読み飛ばし、BOM が無い場合と同じ結果になること。 | encoding | MVP |
| AC-045 | 保存した YAML の先頭に、BOM だけを付ける | 要求本文と機能仕様の fingerprint が変わらず、判定なしになること。 | fingerprint, encoding | MVP |
| AC-046 | 入力ファイルが UTF-16(BOM つき)、または UTF-8 として不正なバイト列を含む | UTF-8 ではないことを示す構造エラーで拒否すること。 | structure-error, encoding | MVP |
| AC-047 | ファイルの先頭以外に BOM(U+FEFF)がある | 構造エラーで拒否すること。 | structure-error, encoding | MVP |
| AC-048 | BOM つきの入力に `apply` を実行する | 書き出したファイルに BOM が付かないこと。 | encoding | MVP |
| AC-049 | 検証先ファイルの先頭に、BOM だけを付ける | Binding の fingerprint が変わり、`binding_stale` になること。 | fingerprint, binding, encoding | 後 |
| AC-050 | 要求の本文を変更 | Scenarioは変化しないこと。 | scenario | 後 |
| AC-051 | Featureの表示IDだけrename | 配下Scenarioの確認とBindingも維持されること。 | feature, scenario, binding | 後 |
| AC-052 | Featureのsatisfiesを空にする | `apply` が構造エラーで拒否すること。 | feature, structure-error | MVP |
| AC-053 | AIが機能仕様を弱めて自分で確認 | 判定状態は消えるが、 `reviewed` の差分が責任者の承認の対象になること。 | ai, review | MVP |
| AC-054 | 確認操作数の計測(Scenario・Bindingを含む) | 性質の異なる実PR3件(機能追加・リファクタリング・要求削除)で、PRあたりのFeature・Scenario・Bindingの確認操作数を計測すること。負担が現実的でなければ設計を見直す。 |  | 後 |
| AC-055 | Scenarioの `authored_by` を `ai` から `human` に書き換え | `unreviewed` になること。 | ai, review | 後 |
| AC-056 | Scenarioの表示IDが、書式に反する、またはファイル名と食い違う | `apply` と `build` が構造エラーで拒否すること。 | structure-error | 後 |
| AC-057 | `source` を持つ要求があり、StrictDoc を実行できない | 終了コード2を返すこと。 | requirement, strictdoc | MVP |
| AC-058 | `source.mid` の MID が、StrictDoc の要求に無い | 構造エラーを報告し、終了コード1を返すこと。 | requirement, strictdoc, structure-error | MVP |
| AC-059 | `apply` の入力に `source.mid` を書く | MID を StrictDoc で確かめ、`statement` を保存せずに Requirement を作ること。 | requirement, strictdoc | MVP |
| AC-060 | `init` を2回実行する | 2回目は何も変えず、結果が同じであること。すでにあるファイルとディレクトリは変わらず、足りないものだけが作られること。 | init | MVP |
| AC-061 | `--fail-on` に `unguaranteed` または `binding_stale` を指定する | 指定できる状態名であり、その状態があれば終了コード1を、無ければ0を返すこと。MVP のあいだは、状態の有無にかかわらず、入力不正として終了コード2で拒否する(終了コード1にはならない)。 | structure-error | 後 |
| AC-062 | 実行したディレクトリに `.markharness/` が無い(親ディレクトリにだけある場合を含む)、または設定ファイルの `schema_version` が未知で `status` を実行 | `init` の実行を促し、終了コード2を返すこと。 | init | MVP |
| AC-063 | approve をせずに、`status --fail-on unreviewed,suspect,dangling,unsatisfied` を CI で実行 | 確認漏れがあれば終了コード1を返し、無ければ0を返すこと。 | review | MVP |
| AC-064 | Featureのsatisfiesを空にする | `build` が構造エラーで拒否すること。 | feature, structure-error | 後 |
| AC-066 | `status` を実行 | 要求を単位にし、判定状態が付く機能を、満たす要求の下に出すこと。`suspect` と `dangling` には理由を添えること。 | status | MVP |
| AC-067 | サブディレクトリで `init` を実行 | 実行したディレクトリの直下に `.markharness/` を作り、そのディレクトリの外には書かないこと。 | init | MVP |
| AC-068 | `init` を実行 | `config.yml` と4つのディレクトリを作り、各ディレクトリに空の `.keep` を置くこと。すでにあるディレクトリに `.keep` が無いときは、足すこと。 | init | MVP |
| AC-069 | `.markharness` が、ディレクトリではなくファイルとして在る状態で `init` を実行 | 何も書かず、終了コード2を返し、標準エラーに失敗した対象( `.markharness` )を含めること。 | init | MVP |
| AC-070 | 管理ディレクトリの中に、書式仕様に定めた名前に合わないファイル( `.keep` を含む)がある状態で `status` を実行 | そのファイルを読まず、構造エラーにしないこと。 | status | MVP |
| AC-071 | RequirementとFeatureの間を含め、2つのファイルが同じUIDを持つ | `status` が構造エラーを報告し、終了コード1を返すこと。 | structure-error | MVP |
| AC-072 | `apply` の入力で、`satisfies` に、どの要求にも当たらない UID を書く | `apply` が構造エラーで拒否し、何も書き込まないこと。 | feature, structure-error | MVP |
| AC-073 | `apply` の入力で、`satisfies` に、どの要求にも当たらない表示IDを書く | `apply` が構造エラーで拒否し、何も書き込まないこと。 | feature, structure-error | MVP |
| AC-074 | Feature を rename または削除し、元の `features/<id>/` が空になる | 空になったディレクトリも削除すること。`feature.yml` 以外のファイルがあれば、残すこと。 | feature | MVP |
| AC-075 | `apply` の入力で、`statement` を持つ既存の Requirement に `source` を書く(または、`source` を持つ既存の Requirement に `statement` を書く) | `apply` が構造エラーで拒否し、何も書き込まないこと。 | requirement, strictdoc, structure-error | MVP |
| AC-076 | `review` に、Feature にも Scenario にも当たらない UID(存在しない UID、要求の UID を含む)を指定する | 何も書き込まず、終了コード2を返すこと。複数の UID のうち1件でも当たれば、どの UID も確認しないこと。 | review | MVP |
| AC-077 | 満たす要求が存在しない Feature に `review` を実行する | 何も書き込まず、終了コード2を返すこと。 | review, feature | MVP |
| AC-078 | `--by` を指定せず、git の `user.name` が未設定で `review` を実行する(一括の対象が0件のときを含む) | 何も書き込まず、終了コード2を返すこと。 | review | MVP |
| AC-079 | `--all-unreviewed` が選んだ要素に、満たす要求が存在しないFeatureが含まれる | そのFeatureを飛ばし、ほかを確認して、終了コード1を返すこと。標準エラーに、飛ばしたFeatureのUIDを含めること。 | review, feature | MVP |
| AC-080 | UIDを指定し、`--all-suspect` を併用する。指定したUIDが確認できない | 何も書き込まず、終了コード2を返すこと。 | review | MVP |
| AC-081 | 確認する要素が0件で、`review --all-unreviewed` を実行する | 何も書き込まず、終了コード0を返すこと。 | review | MVP |
| AC-082 | `review --by <name>` を実行する(git の `user.name` が未設定、または別の値であっても) | `reviewed.by` に `<name>` を記録すること。 | review | MVP |
| AC-083 | `review --by ""` または `review --by " "`(空白だけ)を実行する | 何も書き込まず、終了コード2を返すこと。 | review | MVP |
| AC-084 | `rejected` の要求を満たす Feature に `review` を実行する | 確認を記録し、その Feature は `dangling` のままであること。 | review, feature | MVP |
| AC-085 | Scenario の UID を指定して `review` を実行する | Scenario の確認を記録すること。 | review, scenario | 後 |
| AC-086 | Feature の `id` を変える(配下に Scenario がある) | 配下の Scenario も新しいディレクトリへ移り、旧ディレクトリが空になれば削除されること。Scenario の UID、Binding、`reviewed` は変わらないこと。 | feature, scenario, binding | 後 |
| AC-087 | 配下に Scenario が残る Feature を `remove` する | `apply` が構造エラーで拒否し、何も書き込まないこと。 | feature, scenario, structure-error | 後 |
| AC-088 | 配下の Scenario を同じ入力で `remove` し、Feature も `remove` する | 両方を削除できること。 | feature, scenario | 後 |
| AC-089 | 配下の Scenario を同じ入力で別の Feature へ移し、元の Feature を `remove` する | 反映後に Scenario が残らないので、削除できること。 | feature, scenario | 後 |
| AC-090 | `unguaranteed` と `binding_stale` の Feature を `status` で出す | 理由を添えること。`unguaranteed` は Scenario が無い、または検証手段が未宣言の Scenario の UID、`binding_stale` は `path` が無い、`keyword` が見つからない、`fingerprint` が違う、のどれかであること。 | status | 後 |
| AC-091 | Scenario の `steps` または `results` が空、または空・空白だけの要素、参照先の名前が空の `use:` を含む | `apply` と `build` が構造エラーで拒否し、 `status` が終了コード1を返すこと。 | scenario, structure-error | 後 |
| AC-092 | プロジェクトルートが Git の作業ツリーの外で `bind` を実行する | 何も書かず、終了コード2を返すこと。 | binding, git | 後 |
| AC-093 | `mode: automated` の Binding があり、プロジェクトルートが Git の作業ツリーの外で `status` を実行する | 終了コード2を返すこと。 | binding, git | 後 |
| AC-094 | Binding が無い、または `mode: manual` だけで、Git を使えない状態で `status` を実行する | Git を使わず、判定状態を出すこと。 | binding, git | 後 |
| AC-095 | Git の管理外(untracked だけで、除外されていない)ファイルに `bind` する | 宣言でき、コミット後も `binding_stale` にならないこと。 | binding, git | 後 |
| AC-096 | `.gitignore` で除外されたファイルに `bind` する | 何も書かず、終了コード2を返すこと。 | binding | 後 |
| AC-097 | 存在しない `case_uid`、存在しない `path`、ディレクトリ、シンボリックリンク、見つからない `keyword` を指定して `bind` する | どの場合も、何も書かず、終了コード2を返すこと。 | binding | 後 |
| AC-098 | `--target` の `path` が、絶対パス、`\` を含む、`.` または `..` を含む、`/` で終わる、のどれか | `bind` が何も書かず、終了コード2を返すこと。保存済みのファイルに同じ `path` があれば、 `build` が構造エラーで拒否すること。 | binding, structure-error | 後 |
| AC-099 | 空の `keyword` を指定する、または同じ `path` と `keyword` の組を2回指定する | `bind` が何も書かず、終了コード2を返すこと。保存済みのファイルなら、 `build` が構造エラーで拒否すること。 | binding, structure-error | 後 |
| AC-100 | `--target` を指定して `bind` し直す、または `--mode manual` で `bind` し直す | 既存の `targets` がすべて置き換わる(`manual` では消える)こと。同じ内容で `bind` し直しても、ファイルの内容は変わらないこと。 | binding | 後 |
| AC-101 | `bind --mode` を省く | 何も書かず、終了コード2を返すこと。 | binding | 後 |
| AC-102 | `bind --refresh` を、Binding が無い Scenario、`mode: manual` の Binding、`--mode` または `--target` との併用、のどれかで実行する | 何も書かず、終了コード2を返すこと。 | binding | 後 |
| AC-103 | `bind --refresh` で、既存の `target` の `path` または `keyword` が見つからない | 何も書かず、終了コード2を返すこと。1件でも見つからなければ、どの `target` も更新しないこと。 | binding | 後 |
| AC-104 | `keyword` の大文字小文字だけが違う文字列、UTF-8 でない検証先ファイル | 大文字小文字は区別して見つからないこと。UTF-8 でないファイルでも、バイト列で照合できること。 | binding | 後 |
| AC-105 | `generated/` に、`.keep` と、ULID に当たらない名前のファイルがある状態で `build` と `build --check` を実行する | それらのファイルを、変えず、差分にもしないこと。 | build | 後 |
| AC-106 | `build --check` で、あるべき生成物が無い、内容が違う、Scenario の無い生成物がある | どの場合も、書き込まず、終了コード1を返すこと。 | build | 後 |
| AC-107 | 構造エラーがある状態で `build` と `build --check` を実行する | 生成も削除もせず、差分の検査もせず、構造エラーを報告して終了コード1を返すこと。 | build, structure-error | 後 |
| AC-108 | `apply` と `review` を実行する | `generated/` を変えないこと。 | build | 後 |
| AC-109 | `unguaranteed` の Feature が、`suspect`、`dangling`、`unreviewed` でもある | 状態が重なって出ること。 | status | 後 |
| AC-110 | `binding_stale` の `target` が複数ある | `target` ごとの理由が、その Scenario と所属 Feature の下に出ること。 Scenario が `unreviewed` や `suspect` でも、 `binding_stale` の判定は変わらないこと。 | status, binding | 後 |
| AC-111 | `review --all-unreviewed` と `review --all-suspect` | Scenario も確認すること。所属 Feature が `unreviewed`、`suspect`、`dangling` でも、Scenario を確認できること。 | review, scenario | 後 |
| AC-112 | 検証先のパスが、あとから、ディレクトリになる、またはシンボリックリンクになる | `binding_stale` になること(「`path` が通常のファイルとして存在しない」)。 | binding | 後 |
| AC-113 | `feature`、`con` などの予約語を、Requirement、Feature、Scenario の表示IDに使う(`apply` の入力、または保存済みのファイル) | `apply` が何も書かず構造エラーで拒否し、`status` が終了コード1を返すこと。`feature-a` のように、予約語を含むだけの表示IDは使えること。 | structure-error | 後 |
| AC-114 | 判定状態が付く Feature と Scenario がある状態で `status` を実行 | 行に種類(`feature`、`scenario`)を添え、`unreviewed` または `suspect` の行に、`review` に指定できる UID を添えること。`dangling` だけの行には、UID を添えないこと。 | status, review | 後 |
| AC-115 | Feature に判定状態が無く、配下の Scenario に判定状態が付く状態で `status` を実行 | その Feature を、満たす要求の下に出し、判定状態が付く Scenario だけを、その下に出すこと。判定状態が付かない Feature と Scenario は、出さないこと。 | status, scenario | 後 |
| AC-116 | Scenario が `suspect` の状態で `status` を実行 | 所属 Feature の機能仕様が確認時と違う、という理由を添えること。 | status, scenario | 後 |
| AC-117 | 判定状態の付かない要求と、判定状態の付く要求がある状態で `status` を実行 | 判定状態の付かない要求を出さないこと。`unsatisfied` または `accepted_with_unknowns` が付く要求と、下に出す機能がある要求は出すこと。末尾に、要求の総数と、出した要求の数を添えること。 | status | 後 |
