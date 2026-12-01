---
status: accepted
date: 2026-12-01
---

# 実装言語を Rust とし、書き込みを Plan に集約する

## Context and Problem Statement

`apply` は、反映後の状態に構造エラーがあれば何も書かずに失敗しなければならない。`apply`、`build` には `--check` もある。コマンドごとにファイルを直接書く実装では、原子性と `--check` を、コマンドごとに作り込むことになる。実装言語も未定だった。

## Considered Options

- 案 1: 各コマンドが、ファイルを直接読み書きする。共通処理は関数で共有する。
- 案 2: 判断を純粋関数に集め、コマンドは書き込みの一覧(`Plan`)を返す。ファイルに書くのは1か所だけにする。

## Decision Outcome

選んだ案: 「案 2」。実装言語は Rust とする。

- 反映後の状態を検査してから `Plan` を返すので、構造エラーのときは何も書かない。
- `--check` は `Plan` を書かないだけで、検証は同じになる。
- `reviewed` を書く経路を `review` の `Plan` だけにでき、`apply` の入力の型は `reviewed` を持たない。
- 判定状態の計算は、メモリ上のデータだけでテストできる。

### Consequences

- Good: 原子性、`--check`、確認記録の書き込み口が、構造で守られる。
- Bad: 全ファイルを一度に読み込むため、大きなリポジトリでは起動に時間がかかる。必要になった時点で見直す。

## More Information

- 構成は Design Document の「実装の構成」に書く。
