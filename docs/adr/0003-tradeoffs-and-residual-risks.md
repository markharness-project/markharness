---
status: accepted
date: 2026-11-30
---

# 確認の粒度を単純にし、代償と残るリスクを受け入れる

## Context and Problem Statement

markharness は、確認の仕組みを単純に保つために、いくつかの割り切りをしている。割り切りには代償があり、設計でも解けないリスクも残る。旧設計書を廃止するにあたり、これらを理由とともに残す。

## Decision Outcome

次の割り切りと代償を受け入れる。緩和策は運用で担う。割り切りごとの対案は検討していない。受け入れる代償の記録である。

| 割り切り | 代償 | 緩和策 |
| --- | --- | --- |
| 要求との対応は機能の段でだけ持つ | 1つの機能が複数の要求を満たすと、どの Scenario がどの要求を裏付けるかは表せない | 細かく対応させたい場合は機能を分割する |
| 確認が2段 | 要求の変更が Scenario まで波及すると、確認が2回必要 | 影響が機能で止まる変更は1回で済む |
| 機能仕様(`description`)を照合する | 説明文の修正でも、配下の全 Scenario が `suspect` になる | 機能仕様は短く、保証する振る舞いだけを書く |
| 要求は `statement` の fingerprint で照合する | 誤字修正でも、満たす全 Feature が `suspect` になる | 要求本文と機能仕様の誤字修正は、1つの PR にまとめる |
| 要求・機能仕様の正規化は CRLF → LF のみ。Binding は生バイト列 | インデントや行末空白の整形でも `suspect` になる。Binding は改行コードの変更でも `binding_stale` になる | 整形だけの変更は、内容の変更と分けてコミットする |
| `reviewed.by` は自己申告 | AI や本人が、自分で確認を書ける | 責任者による最終 approve(CODEOWNERS・必須レビュー)。開発者がレビュアーを兼ねる場合、これが唯一の第三者確認 |
| 確認をファイルに書く | 同じ要素を並行で確認すると、merge で衝突する | 衝突は該当ファイルに限られる。解消後に `review` し直す |
| Binding の `fingerprint` は検証先ファイル全体のハッシュ | 同じファイルの別テストを直しても `binding_stale` になる | `bind --refresh` で更新する。誤検知の量を計測する |
| ファイル名は表示ID | rename や移動でパスが変わり、差分が削除と追加に見える | `apply` が UID 照合で移動し、結果に旧パスを出す |
| 状態は残った Feature が保持する | 要求と関連 Feature をすべて消す削除は判定されない | 要求ファイルの変更を CODEOWNERS の承認対象にする |
| 不明点を残した `accepted` を許す | 不明点が放置される | `accepted_with_unknowns` を参考表示する |
| `accepted` の要求には機能と保証が必要(`unsatisfied`・`unguaranteed` で CI 停止) | テストで検証できない要求や機能も止まる | そうした要求が出た時点で、除外の手段を決める |
| Scenario の手順は1組、共通手順は Feature 単位 | 共通手順の名前空間が広くなり、Feature 間の移動で展開結果が変わり得る | Feature を小さく切る |
| `mode: manual` は宣言だけで `unguaranteed` を解消できる | 実際に手動検証したかは確かめられない(実行実績は持たない) | Binding の変更を責任者の approve 対象にし、`status` で manual の件数を表示する |

### 設計でも解けないリスク

- **共通原因の誤り。** 同じ AI が同じ誤解からテストコードとテスト知識の両方を作ると、両者は一致したまま間違う。要求の `origin` を Issue などの一次資料に限る運用で緩和する。
- **確認の形骸化。** 未確認が多いと、`review --all-unreviewed` で一括承認される。PR ごとの確認件数を計測して監視する。
- **コードだけの挙動変更。** テスト知識を変えない PR は、何も検知されない。レビューで拾うしかない。
- **テストコードに隠れた検証。** ステップ定義内の assert は、テスト知識に現れず、`fingerprint` もカバーしない。

### Consequences

- Good: 確認の仕組みが単純で、判定が説明しやすい。
- Bad: 人の判断と運用ルールに任せる部分が増える。

## More Information

- 関連: [ADR 0001](0001-requirements-exclude-acceptance-criteria.md)、[ADR 0002](0002-requirements-are-primary-source.md)
- 運用の推奨は User Guide の「運用」に書く。
