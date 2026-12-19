# テストの変更の解消に、人の確認を要する

Binding の fingerprint は、Scenario の確認記録だけに持たせる。確認記録に確認時の Binding(`mode`、検証先、各検証先の fingerprint)の写しを残し、今の Binding や検証先の内容と違えば、Scenario を `unreviewed` にする。基準値を確認なしに更新できる操作があると、テストの変更が人の確認なしに解消され、ADR 0006 と同じく、書き換えの検出が責任者の承認だけに頼ることになるため。

## Considered Options

- Binding に fingerprint を持たせ、`bind --refresh` で更新する。採っていたが、refresh はテストの変更を認める判断を含むのに、AI が実行でき、確認の記録も残らないため退けた。
- Binding の fingerprint を残し、確認記録にも写しを持たせる。基準値が2つになり、テストの変更で `binding_stale` と `unreviewed` が両方出るうえ、Binding の基準値を更新する段に意味が無いため退けた。
- Binding に、Scenario とは別の確認記録を持たせる。確認の段と操作が増え、`review <uid>` が Scenario と Binding のどちらを指すかも曖昧になるため退けた。

## Consequences

- 検証先のファイルが変わると、そのファイルを検証先にするすべての Scenario が再確認になる。見逃しを避けることを、誤検知を減らすことより優先する。
- fingerprint を取る処理が、`bind` から `review` に移る。`mode: automated` の Binding がある Scenario の `review` は、`--by` を指定しても Git を要する。
- 言語ごとの解析を本体の外の拡張で作るときは、拡張は判定を厳しくするか、表示を足すだけにし、緩めない。拡張の誤りが見逃しにならないようにするため。
