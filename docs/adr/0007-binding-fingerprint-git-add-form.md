---
status: accepted
date: 2026-12-01
---

# Binding の fingerprint を git add が格納する形で取る

## Context and Problem Statement

Binding の fingerprint は、作業ツリーの改行変換設定に左右されてはならない。当初は「Git の blob から取る」と書いたが、`bind` はコミット前に実行するため、blob がまだ無い。また、`core.autocrlf` を有効にした環境では、blob 自体が add 時に変換される。

## Considered Options

- 案 1: コミット済みの blob だけから取る。`bind` でコミット前のファイルを扱えない。
- 案 2: 作業ツリーの生バイト列から取る。`core.autocrlf` で値が変わる。
- 案 3: `git add` が格納する形(フィルタ適用後)にして取る。

## Decision Outcome

選んだ案: 「案 3」。`bind` と `status` が同じ規則で取るので、コミット前後で値が変わらない。格納する形にした後は、正規化しない。

### Consequences

- Good: コミット前に `bind` でき、作業ツリーの改行変換設定にも左右されない。
- Bad: Git のフィルタの挙動に依存する。実装は Git の仕組みを使い、自前で再現しない。

## More Information

- 関連: [ADR 0003](0003-tradeoffs-and-residual-risks.md)(Binding の改行コードの割り切り)
