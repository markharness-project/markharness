---
status: accepted
date: 2026-11-30
---

# 旧設計書を廃止し、要件定義書と Design Document に一本化する

## Context and Problem Statement

[ADR 0002](0002-requirements-are-primary-source.md) は、要件定義書を一次資料とし、旧設計書(`docs/テスト知識トレーサビリティ ツール設計.md`)を、作り直すまでの参考資料として残すと決めた。その後、旧設計書の内容を調べると、利用者に見える振る舞いと取り決めは、要件定義書、Feature Map、User Guide、`spec/Formatting.md`、`tests/acceptance.md` にすべて入っていた。旧設計書にしかなかったのは、判断の理由(トレードオフと残るリスク)だけだった。参考資料を残すと、食い違いの危険と二重管理が続く。

## Decision Outcome

ADR 0002 の決定を引き継ぎ、旧設計書の扱いだけを改める。要件定義書を一次資料とする。旧設計書は参考資料として残さず、削除する。

- 一次資料: 要件定義書(L1〜L3。UID は `MH-L1`〜`MH-L3`)
- 構成と仕組み: Design Document(UID は `MH-DD`)
- 判断の理由: ADR。旧設計書のトレードオフと残るリスクは [ADR 0003](0003-tradeoffs-and-residual-risks.md) に移した。
- v1 で扱わないこと・将来検討は、要件定義書に書かれていないものを扱わないと見なし、明記しない。

### Consequences

- Good: 正本が要件定義書の1か所になり、旧設計書との食い違いが起きない。
- Bad: 旧設計書にあった、実験の根拠や由来の説明は、Git の履歴にしか残らない。

## More Information

- 置き換える ADR: [ADR 0002](0002-requirements-are-primary-source.md)。一次資料の決定は、この ADR が引き継ぐ。
