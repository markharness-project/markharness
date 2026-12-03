# StrictDoc の文書を書くときのルール

`docs/strictdoc/` の `.sdoc` ファイルと、`spec/Formatting.md` を編集するときに従う。要件定義書(L1〜L3)を編集するときは、さらに `requirements.md` に従う。

## 文書の種類と書き先

内容に合う文書に書く。迷ったときは、次の表で決める。

| 文書            | 文書の UID             | 書くもの                               |
| --------------- | ---------------------- | -------------------------------------- |
| User Guide      | `MH-UG`                | ツールの使い方、推奨する運用           |
| Feature Map     | `MH-FEATURE-MAP`       | 機能の概観(利用者の視点)               |
| Developer Guide | `MH-DG`                | このリポジトリで開発する人の約束       |
| L1              | `MH-L1`                | 利用者の求め(`requirements.md` を参照) |
| L2              | `MH-L2`                | 利用者に見える振る舞いと制約(同上)     |
| L3              | `MH-L3`                | 内部の取り決め(同上)                   |
| Design Document | `MH-DD`                | 構成と仕組みの説明                     |
| 書式仕様        | (`spec/Formatting.md`) | 入力ファイルの書式                     |

ファイルを探すときは、UID で検索する(例: `grep -r "UID: MH-DD" docs/strictdoc`)。

StrictDoc の外に書くもの:

| 書くもの                     | 書き先                |
| ---------------------------- | --------------------- |
| 判断の理由、不要になった理由 | `docs/adr/`           |
| 用語                         | `GLOSSARY.md`         |
| 受け入れ基準                 | `tests/acceptance.md` |

## 参照の書き方

ファイル名や番号は、変更で参照が切れる。次のとおり書く。

- StrictDoc の文書から、他の文書や要求を参照するときは、`[LINK: <UID>]` を使う。ファイル名・番号・パスを書かない。
- 要求の本文中で、他の要求に触れるときも、`[LINK: <UID>]` を使う。
- Markdown(ADR など)や、`AGENTS.md`、`docs/rules/` から StrictDoc の文書を指すときは、文書の UID かタイトルで書く。番号つきのファイル名は書かない。
- パスを書いてよいのは、位置が安定したもの(`docs/strictdoc/`、`spec/Formatting.md`、`docs/adr/`、`docs/rules/`、`GLOSSARY.md`)に限る。
- 例や説明のための仮のパスは、実在の文書のパスにしない。

## 文書の命名と表記

- ファイル名は `markharness_<番号>_<名前>.sdoc` とし、`docs/strictdoc/` に置く。番号は、StrictDoc 本体の付け方に倣う。
- タイトルに `markharness` を入れるのは、Feature Map と L1〜L3 とする。
- `markharness` は、文章でも小文字で書く。
- 本家の書式に合わせる。文書の冒頭に `VERSION`、`DATE`、`PREFIX` を書き、`[GRAMMAR]` で要素を定義する。Feature Map と Design Document は `VIEW_STYLE: Narrative` とする。

## Feature Map

- 各 FEATURE は、`Parent` 関係で、対応する L1 の UID を指す。L1〜L3 を変えたときは、Feature Map の対応を確かめる。

## 図

- 図は Mermaid で書く。`.. raw:: html` の下に、字下げして `<pre class="mermaid">` を置く。字下げが無いと、RST が崩れる。
- 図の用語は、`GLOSSARY.md` に合わせる。
- 編集後は、`strictdoc export` に加えて、ブラウザで描画を確かめる。

## 要求の要約との整合

User Guide など、要求の内容を要約して載せる文書がある。要約は一次資料ではなく、情報源にならない。

- 要求の内容を変えるときは、先に要件定義書(L1〜L3)を直し、そのあとで要約を合わせる。
- 要約と要件定義書が食い違うときは、要件定義書を正とする。
- Feature Map も、要求の内容を要約して載せる文書であり、一次資料ではない。機能の内容を変えるときは、先に要件定義書(L1〜L3)を直し、そのあとで Feature Map を合わせる。

## 編集後の確認

- `strictdoc export . --output-dir <一時ディレクトリ>` を実行し、エラーなしで完了することを確認する。
- RST では、強調記号(`**`)の直後に日本語を続けない。記法エラーになる。
- 実行後に生成される `__pycache__/` は、コミットしない。
