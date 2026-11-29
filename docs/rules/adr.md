# ADR のルール

ADR(`docs/adr/`)を追加・編集するときのルール。書式は MADR(Markdown Architectural Decision Records)とする。

## 追加

- `docs/adr/template.md` をコピーし、`NNNN-短いタイトル.md`(連番、英小文字のハイフン区切り)で保存する。
- 使わない任意の節は、削除する。

## 変更

- 古い ADR の本文は書き換えない。直してよいのは `status` と、後継へのリンクだけ。
- 決定が変わったら、新しい ADR を追加する。古いほうの `status` を `superseded by ADR-NNNN` に変える。
- 決定が不要になり、後継がない場合は、`status` を `deprecated` にする。

## 削除

- ADR は削除しない。
- 削除してよいのは、誤作成・重複・機密の混入だけ。その場合は、コミットメッセージに理由を書く。
