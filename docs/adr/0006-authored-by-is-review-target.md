---
status: accepted
date: 2026-12-01
---

# authored_by を再確認の照合対象に含める

## Context and Problem Statement

AI が書いた未確認の要素は、`authored_by: ai` で識別して可視化する(TKT-ST-013)。`authored_by` が再確認の照合対象でないと、AI が `human` に書き換えて、この可視化を逃れられる。書き換えの検出を責任者の approve だけに頼ると、見落としうる。

## Decision Outcome

Feature と Scenario の `unreviewed` の照合対象に、`authored_by` を含める。確認記録(`reviewed`)に、確認時の `authored_by` を持たせる。`authored_by` が確認時と違えば、`unreviewed` になる。

### Consequences

- Good: 書き換えが、機械的に検出される。
- Bad: 人が `authored_by` を直したいだけでも、再確認が必要になる。

## More Information

- 関連: [ADR 0003](0003-tradeoffs-and-residual-risks.md)(`reviewed.by` は自己申告)
