# ファイルアーカイバー

高性能な圧縮と重複排除機能を備えたRust製ファイルアーカイブツール

## 特徴

- **高圧縮率**: Zstandard（zstd）アルゴリズムを使用し、圧縮レベル19以上で高い圧縮率を実現
- **重複排除**: SHA-256ハッシュによる重複ファイルの自動検出と排除
- **完全な属性保存**: ファイルのパーミッション、タイムスタンプ、所有者情報を完全に保存・復元
- **並列処理**: Rayonを使用した高速な並列圧縮とハッシュ計算
- **セキュリティ**: パストラバーサル攻撃やシンボリックリンク攻撃からの保護
- **大容量ファイル対応**: ストリーミング処理により、大きなファイルもメモリ効率的に処理

## インストール

### 前提条件

- Rust 1.70以上
- Cargo

### ビルド方法

```bash
# リポジトリをクローン
git clone <repository-url>
cd file-archiver

# リリースビルド
cargo build --release

# バイナリは target/release/file-archiver に生成されます
```

### インストール

```bash
# システムにインストール
cargo install --path .
```

## 使用方法

### アーカイブの作成

```bash
# 基本的な使用方法
file-archiver create <ソースディレクトリ> <アーカイブファイル>

# 例: ドキュメントフォルダをアーカイブ
file-archiver create ~/Documents backup.rarch

# 圧縮レベルを指定（1-22、デフォルト: 19）
file-archiver create ~/Documents backup.rarch -l 22

# 詳細ログを表示
file-archiver create ~/Documents backup.rarch --verbose
```

### アーカイブの内容を表示

```bash
# 基本的な使用方法
file-archiver list <アーカイブファイル>

# 例: アーカイブの内容を確認
file-archiver list backup.rarch

# 詳細情報を表示
file-archiver list backup.rarch --detailed

# 詳細ログと整合性検証を実行
file-archiver list backup.rarch --verbose
```

### アーカイブの展開

```bash
# 基本的な使用方法
file-archiver extract <アーカイブファイル> <展開先ディレクトリ>

# 例: アーカイブを復元
file-archiver extract backup.rarch ~/restored

# セキュリティ制限を指定
file-archiver extract backup.rarch ~/restored \
  --max-archive-size 10737418240 \
  --max-entry-count 1000000 \
  --max-file-size 5368709120 \
  --max-path-length 4096

# 詳細ログを表示
file-archiver extract backup.rarch ~/restored --verbose
```

### コマンドオプション

#### create コマンド

- `<SOURCE_DIR>`: アーカイブ対象のソースディレクトリ
- `<ARCHIVE_FILE>`: 出力するアーカイブファイルのパス
- `-l, --compression-level <LEVEL>`: 圧縮レベル（1-22、デフォルト: 19）
- `-v, --verbose`: 詳細ログ出力を有効にする

#### list コマンド

- `<ARCHIVE_FILE>`: 表示するアーカイブファイルのパス
- `-d, --detailed`: 詳細情報を表示する
- `-v, --verbose`: 詳細ログ出力と整合性検証を有効にする

#### extract コマンド

- `<ARCHIVE_FILE>`: 展開するアーカイブファイルのパス
- `<DEST_DIR>`: 展開先のディレクトリ
- `--max-archive-size <SIZE>`: アーカイブファイルの最大サイズ（バイト）
- `--max-entry-count <COUNT>`: エントリの最大数
- `--max-file-size <SIZE>`: 個別ファイルの最大サイズ（バイト）
- `--max-path-length <LENGTH>`: パスの最大長（文字数）
- `-v, --verbose`: 詳細ログ出力を有効にする

## アーカイブファイル形式

本ツールは独自のバイナリ形式（.rarch）を使用します。

詳細な仕様は [FORMAT.md](FORMAT.md) を参照してください。

### 概要

```
┌─────────────────────────────────────┐
│ ヘッダー                              │
│ - マジックナンバー: "RARCH"          │
│ - バージョン: u32                     │
│ - 作成日時: SystemTime               │
│ - エントリ数: u64                     │
│ - メタデータオフセット: u64           │
│ - チェックサム: SHA-256              │
├─────────────────────────────────────┤
│ コンテンツセクション                  │
│ - ContentId: u64                     │
│ - データサイズ: u64                   │
│ - 圧縮フラグ: u8                      │
│ - ダイジェスト: SHA-256              │
│ - データ: [u8]                        │
│ （重複排除により一意のコンテンツのみ）│
├─────────────────────────────────────┤
│ メタデータセクション                  │
│ - エントリ情報（パス、属性、参照）    │
└─────────────────────────────────────┘
```

## パフォーマンス

### ベンチマーク結果

詳細なパフォーマンス情報は [PERFORMANCE.md](PERFORMANCE.md) を参照してください。

### 最適化のヒント

- **圧縮レベル**: 高速処理が必要な場合はレベル1-3、最大圧縮が必要な場合はレベル19-22を使用
- **並列処理**: 複数のCPUコアを活用して自動的に並列処理を実行
- **大容量ファイル**: 100MB以上のファイルは自動的にストリーミング処理

## セキュリティ

本ツールは以下のセキュリティ対策を実装しています：

- **パストラバーサル攻撃の防止**: ".."を含むパスや絶対パスを拒否
- **シンボリックリンク検証**: リンク先が展開先ディレクトリ外を指していないか検証
- **リソース制限**: アーカイブサイズ、エントリ数、ファイルサイズに制限を設定可能
- **整合性検証**: SHA-256チェックサムによるデータ整合性の保証

## 技術仕様

### 使用ライブラリ

- **clap**: コマンドライン引数解析
- **zstd**: Zstandard圧縮
- **sha2**: SHA-256ハッシュ計算
- **rayon**: 並列処理
- **bincode**: バイナリシリアライゼーション
- **walkdir**: ディレクトリ走査
- **filetime**: タイムスタンプ操作
- **indicatif**: プログレスバー表示

### システム要件

- Linux/Unix系OS（Windowsは部分的にサポート）
- 64ビットシステム推奨
- 利用可能なメモリ: 最低512MB、推奨2GB以上

## 開発

### テストの実行

```bash
# 単体テストと統合テスト
cargo test

# 特定のテストを実行
cargo test --test integration_test

# セキュリティテスト
cargo test --test security_test
```

### ベンチマークの実行

```bash
# パフォーマンスベンチマーク
cargo bench
```

### コードフォーマット

```bash
# コードフォーマット
cargo fmt

# リント
cargo clippy
```

## ライセンス

このプロジェクトはMITライセンスの下で公開されています。

## 貢献

バグ報告や機能リクエストは、GitHubのIssueで受け付けています。
プルリクエストも歓迎します。

## 変更履歴

詳細な変更履歴は [CHANGELOG.md](CHANGELOG.md) を参照してください。

## サポート

問題が発生した場合は、以下を確認してください：

1. 最新バージョンを使用しているか
2. システム要件を満たしているか
3. エラーメッセージの内容

それでも解決しない場合は、GitHubのIssueで報告してください。
