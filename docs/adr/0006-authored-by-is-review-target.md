# authored_by を再確認の照合対象に含める

AI が書いた未確認の要素は `authored_by: ai` で可視化する(TKT-ST-013)が、`authored_by` が再確認の照合対象でないと、AI が `human` に書き換えて逃れられる。書き換えの検出を責任者の approve だけに頼ると、見落としうる。そこで `unreviewed` の照合対象に `authored_by` を含め、確認記録に確認時の値を持たせる。

## Consequences

- 書き換えが機械的に検出される。
- 人が `authored_by` を直したいだけでも、再確認が必要になる。
- `reviewed.by` は自己申告なので、責任者の approve が最終の第三者確認になる。
