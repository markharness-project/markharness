# Binding の fingerprint を git add が格納する形で取る

Binding の fingerprint は、作業ツリーの改行変換設定に左右されてはならない。そこで `git add` が格納する形(フィルタ適用後)にして取り、`bind` と `status` が同じ規則を使う。格納する形にした後は、正規化しない。

## Considered Options

- コミット済みの blob だけから取る。`bind` はコミット前に実行するので、blob がまだ無い。
- 作業ツリーの生バイト列から取る。`core.autocrlf` で値が変わる。

## Consequences

- コミット前に `bind` でき、コミット前後で値が変わらない。
- Git のフィルタの挙動に依存する。実装は Git の仕組みを使い、自前で再現しない。
- Git を要する処理は、この fingerprint を取る処理と、`review` が確認者名の既定値を取る処理に限る(`--by` を指定すれば、後者も Git を要しない)。
