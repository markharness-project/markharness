# 要件定義書を一次資料とし、旧設計書を置かない

旧設計書の内容は、要件定義書・Feature Map・User Guide・`spec/Formatting.md`・`tests/acceptance.md` にすべて入っていた。そこで要件定義書(L1〜L3)を一次資料とし、旧設計書は削除する。構成と仕組みは Design Document に、判断の理由は ADR に書く。要求の階層は、L1 が利用者の求め、L2 が利用者に見える振る舞いと制約、L3 が検証できる内部の取り決めである。

## Considered Options

- 旧設計書を、作り直すまでの参考資料として残す。食い違いと二重管理が続くので、退けた。

## Consequences

- 正本が要件定義書の1か所になる。
