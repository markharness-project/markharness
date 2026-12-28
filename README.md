# markharness

markharness は、要求・機能・テストの紐づけを、変更後も人の確認付きで維持するためのツールです。

## インストール

Rust の最新の安定版と Git が必要です。

```sh
cargo install --git https://github.com/markharness-project/markharness --locked
```

`markharness gui` を使うには、[markharness-gui](https://github.com/markharness-project/markharness-gui) も入れます。

```sh
cargo install --git https://github.com/markharness-project/markharness-gui --locked
```

## 文書

文書は <https://markharness.com/docs/> で公開しています。

- 使い方: [User Guide](https://markharness.com/docs/?a=MH-UG)
- 機能の概観: [Feature Map](https://markharness.com/docs/?a=MH-FEATURE-MAP)
- 開発に参加する方: [Developer Guide](https://markharness.com/docs/?a=MH-DG)
- 要件: [L1](https://markharness.com/docs/?a=MH-L1)、[L2](https://markharness.com/docs/?a=MH-L2)、[L3](https://markharness.com/docs/?a=MH-L3)
- 設計: [Design Document](https://markharness.com/docs/?a=MH-DD)
- 書式仕様: [spec/Formatting.md](spec/Formatting.md)

StrictDoc の原文は、[docs/strictdoc/](docs/strictdoc/) にあります。

## ライセンス

MIT または Apache-2.0 のどちらかを選べます([LICENSE-MIT](LICENSE-MIT)、[LICENSE-APACHE](LICENSE-APACHE))。
