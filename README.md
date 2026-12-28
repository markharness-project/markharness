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

- 使い方: [User Guide](docs/strictdoc/markharness_01_user_guide.sdoc)
- 開発に参加する方: [Developer Guide](docs/strictdoc/markharness_11_developer_guide.sdoc)
- 要件・設計: [docs/strictdoc/](docs/strictdoc/)
- 書式仕様: [spec/Formatting.md](spec/Formatting.md)

## ライセンス

MIT または Apache-2.0 のどちらかを選べます([LICENSE-MIT](LICENSE-MIT)、[LICENSE-APACHE](LICENSE-APACHE))。
