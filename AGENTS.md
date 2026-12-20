# AGENTS.md

markharness は、AI 開発における要求・機能・テストの紐づけを、変更後も人の確認付きで維持するツールである。このリポジトリは、現在、要件と設計の文書を StrictDoc で管理している。

## 文書の場所

- `docs/strictdoc/`: StrictDoc の文書(User Guide、Feature Map、Developer Guide、L1〜L3 の要件、Design Document)
- `spec/Formatting.md`: 入力ファイルの書式と、`status --json` の出力の形
- `docs/adr/`: 判断の理由(ADR)
- `.markharness/`: このリポジトリ自身の要求・機能・Scenario(受け入れ条件)・Binding
- `GLOSSARY.md`: 用語集

## ルール

- StrictDoc の文書(`docs/strictdoc/`、`spec/`)を編集するときは、先に `docs/rules/strictdoc.md` を読み、従う。
- 要件定義書(L1〜L3。UID は `MH-L1`〜`MH-L3`)を編集するときは、さらに `docs/rules/requirements.md` を読み、従う。
- このリポジトリでファイルを変更する・コミットする・PR を作るときは、変更する前に、Developer Guide(`MH-DG`)を読み、従う。
- 用語は `GLOSSARY.md` を使う。新しい用語を決めたら、そこに書く。
- 文章(文書・ADR・コメント・PR の説明)を書くときは、先に `docs/rules/writing.md` を読み、従う。
- 公開 API(Developer Guide の「版の付け方」)を変える、または仕様どおりに動かなかった振る舞いを直すときは、`CHANGELOG.md` に書き、リリースの PR で版を上げるよう、利用者に促す。
- 判断の理由は、`docs/adr/` に ADR として残す。ADR を追加・編集・削除するときは、先に `docs/rules/adr.md` を読み、従う。
- 変更をレビューするときは、先に `docs/rules/review.md` を読み、従う。
- 作業中に、今は必要ないが後で直すべきもの、または独立して直せるものを見つけたら、GitHub の issue にするか、今の作業に含めるかを利用者に相談する。AI が自分で決めない。置き場の詳細は `docs/agents/issue-tracker.md` に従う。

## AGENTS.md の運用ルール

このファイルは「地図とポインタ」に徹し、肥大化させない。100 行を超えないこと。

- **書いてよいこと:** プロジェクト全体の不変の制約(境界・禁止事項)と、詳細文書への 1 行ポインタ(「〇〇するときは `docs/rules/xxx.md` を読む」)。
- **書かないこと:** 詳細な手順や規約の本文、他文書との重複、特定の AI ツールやモデルに依存するワークアラウンド・プラグイン指定。
- **ルールを増やすとき:** 本体は `docs/rules/` に書き、このファイルにはトリガー条件とリンクを 1 行だけ追加する。
- **判定の問い:** その行を消すと、AI は実際に間違えるか。間違えないなら書かない。
