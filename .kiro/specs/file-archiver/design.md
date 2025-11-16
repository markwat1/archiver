# 設計書

## 概要

ファイルアーカイバーは、Rustで実装される高性能なファイルアーカイブシステムです。Zstandard圧縮アルゴリズムを使用して高い圧縮率を実現し、SHA-256ハッシュによる重複排除機能を備えています。本システムは、ディレクトリ構造とファイル属性を完全に保存し、復元する機能を提供します。

## アーキテクチャ

### システム構成図

```mermaid
graph TD
    CLI[CLIインターフェース] --> Archiver[アーカイバーコア]
    CLI --> Extractor[展開エンジン]
    
    Archiver --> Scanner[ファイルスキャナー]
    Archiver --> Compressor[圧縮エンジン]
    Archiver --> Dedup[重複排除エンジン]
    Archiver --> Writer[アーカイブライター]
    
    Scanner --> FileSystem[ファイルシステム]
    Compressor --> Zstd[Zstd圧縮ライブラリ]
    Dedup --> Hasher[SHA-256ハッシャー]
    Writer --> Archive[アーカイブファイル]
    
    Extractor --> Reader[アーカイブリーダー]
    Extractor --> Decompressor[解凍エンジン]
    Extractor --> Restorer[ファイル復元エンジン]
    
    Reader --> Archive
    Decompressor --> Zstd
    Restorer --> FileSystem
```

### レイヤー構造

1. **プレゼンテーション層**: CLIインターフェース
2. **アプリケーション層**: アーカイバーコア、展開エンジン
3. **ドメイン層**: ファイルスキャナー、圧縮エンジン、重複排除エンジン
4. **インフラストラクチャ層**: ファイルシステムアクセス、アーカイブファイルI/O

## コンポーネントと インターフェース

### 1. CLIインターフェース (`cli.rs`)

コマンドライン引数を解析し、適切な処理を実行します。

```rust
pub struct CliArgs {
    pub command: Command,
    pub verbose: bool,
}

pub enum Command {
    Create {
        source_dir: PathBuf,
        archive_path: PathBuf,
        compression_level: u8,
    },
    Extract {
        archive_path: PathBuf,
        dest_dir: PathBuf,
    },
}

pub fn parse_args() -> Result<CliArgs, CliError>;
pub fn run(args: CliArgs) -> Result<(), AppError>;
```

### 2. ファイルスキャナー (`scanner.rs`)

ディレクトリを再帰的にスキャンし、ファイルとディレクトリのメタデータを収集します。

```rust
pub struct FileEntry {
    pub path: PathBuf,
    pub relative_path: PathBuf,
    pub metadata: FileMetadata,
    pub entry_type: EntryType,
}

pub struct FileMetadata {
    pub size: u64,
    pub permissions: u32,
    pub modified_time: SystemTime,
    pub created_time: SystemTime,
    pub accessed_time: SystemTime,
    pub uid: Option<u32>,
    pub gid: Option<u32>,
}

pub enum EntryType {
    File,
    Directory,
    Symlink { target: PathBuf },
}

pub struct Scanner;

impl Scanner {
    pub fn scan_directory(path: &Path) -> Result<Vec<FileEntry>, ScanError>;
}
```

### 3. 圧縮エンジン (`compressor.rs`)

ファイルの圧縮可否を判定し、適切に圧縮を実行します。

```rust
pub struct Compressor {
    compression_level: i32,
}

pub struct CompressionResult {
    pub compressed_data: Vec<u8>,
    pub original_size: u64,
    pub compressed_size: u64,
    pub was_compressed: bool,
}

impl Compressor {
    pub fn new(level: i32) -> Self;
    pub fn compress_file(&self, path: &Path) -> Result<CompressionResult, CompressionError>;
    pub fn is_already_compressed(path: &Path) -> bool;
    pub fn decompress(&self, data: &[u8]) -> Result<Vec<u8>, CompressionError>;
}
```

**圧縮済みファイルの判定ロジック**:
- ファイル拡張子チェック: `.zip`, `.gz`, `.bz2`, `.xz`, `.7z`, `.rar`, `.jpg`, `.jpeg`, `.png`, `.gif`, `.mp3`, `.mp4`, `.avi`, `.mkv`など
- マジックナンバーチェック: ファイルの先頭バイトで形式を判定

### 4. 重複排除エンジン (`deduplication.rs`)

ファイルのハッシュ値を計算し、重複を検出します。

```rust
pub struct DeduplicationEngine {
    hash_map: HashMap<Digest, ContentId>,
    content_store: HashMap<ContentId, Vec<u8>>,
    next_content_id: ContentId,
}

pub type Digest = [u8; 32]; // SHA-256
pub type ContentId = u64;

pub struct DeduplicationResult {
    pub content_id: ContentId,
    pub is_duplicate: bool,
    pub digest: Digest,
}

impl DeduplicationEngine {
    pub fn new() -> Self;
    pub fn add_content(&mut self, data: Vec<u8>) -> DeduplicationResult;
    pub fn get_content(&self, content_id: ContentId) -> Option<&[u8]>;
    pub fn calculate_digest(data: &[u8]) -> Digest;
}
```

### 5. アーカイブライター (`archive_writer.rs`)

アーカイブファイルの構造を定義し、データを書き込みます。

```rust
pub struct ArchiveWriter {
    file: BufWriter<File>,
    entries: Vec<ArchiveEntry>,
    content_map: HashMap<ContentId, u64>, // ContentId -> ファイル内オフセット
}

pub struct ArchiveEntry {
    pub relative_path: PathBuf,
    pub metadata: FileMetadata,
    pub entry_type: EntryType,
    pub content_id: Option<ContentId>,
    pub digest: Option<Digest>,
}

impl ArchiveWriter {
    pub fn create(path: &Path) -> Result<Self, IoError>;
    pub fn add_entry(&mut self, entry: ArchiveEntry, data: Option<&[u8]>) -> Result<(), IoError>;
    pub fn finalize(self) -> Result<ArchiveStats, IoError>;
}
```

### 6. アーカイブリーダー (`archive_reader.rs`)

アーカイブファイルを読み込み、メタデータとコンテンツを取得します。

```rust
pub struct ArchiveReader {
    file: BufReader<File>,
    header: ArchiveHeader,
    entries: Vec<ArchiveEntry>,
    content_map: HashMap<ContentId, u64>,
}

pub struct ArchiveHeader {
    pub version: u32,
    pub created_at: SystemTime,
    pub entry_count: u64,
    pub checksum: [u8; 32],
}

impl ArchiveReader {
    pub fn open(path: &Path) -> Result<Self, IoError>;
    pub fn verify_integrity(&self) -> Result<(), IntegrityError>;
    pub fn get_entries(&self) -> &[ArchiveEntry];
    pub fn read_content(&mut self, content_id: ContentId) -> Result<Vec<u8>, IoError>;
}
```

### 7. 展開エンジン (`extractor.rs`)

アーカイブからファイルとディレクトリを復元します。

```rust
pub struct Extractor {
    decompressor: Compressor,
}

pub struct ExtractionStats {
    pub files_extracted: usize,
    pub directories_created: usize,
    pub total_size: u64,
}

impl Extractor {
    pub fn new() -> Self;
    pub fn extract(&self, archive_path: &Path, dest_dir: &Path) -> Result<ExtractionStats, ExtractError>;
    fn restore_file(&self, entry: &ArchiveEntry, data: &[u8], dest_path: &Path) -> Result<(), IoError>;
    fn restore_metadata(&self, path: &Path, metadata: &FileMetadata) -> Result<(), IoError>;
}
```

## データモデル

### アーカイブファイル形式

```
┌─────────────────────────────────────┐
│ ヘッダー                              │
│ - マジックナンバー: "RARCH" (5 bytes)│
│ - バージョン: u32                     │
│ - 作成日時: u64 (Unix timestamp)     │
│ - エントリ数: u64                     │
│ - メタデータオフセット: u64           │
│ - チェックサム: [u8; 32]              │
├─────────────────────────────────────┤
│ コンテンツセクション                  │
│ ┌─────────────────────────────────┐ │
│ │ ContentId: u64                  │ │
│ │ データサイズ: u64                │ │
│ │ 圧縮フラグ: u8                   │ │
│ │ ダイジェスト: [u8; 32]           │ │
│ │ データ: [u8; size]               │ │
│ └─────────────────────────────────┘ │
│ ... (繰り返し)                       │
├─────────────────────────────────────┤
│ メタデータセクション                  │
│ ┌─────────────────────────────────┐ │
│ │ エントリ情報                     │ │
│ │ - パス長: u16                    │ │
│ │ - パス: String (UTF-8)           │ │
│ │ - エントリタイプ: u8              │ │
│ │ - ContentId: Option<u64>        │ │
│ │ - メタデータ: FileMetadata       │ │
│ └─────────────────────────────────┘ │
│ ... (繰り返し)                       │
└─────────────────────────────────────┘
```

### シリアライゼーション

- **形式**: バイナリ形式（効率性のため）
- **エンコーディング**: bincode または独自のバイナリプロトコル
- **エンディアン**: リトルエンディアン

## エラー処理

### エラー型の階層

```rust
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("スキャンエラー: {0}")]
    Scan(#[from] ScanError),
    
    #[error("圧縮エラー: {0}")]
    Compression(#[from] CompressionError),
    
    #[error("I/Oエラー: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("整合性エラー: {0}")]
    Integrity(#[from] IntegrityError),
    
    #[error("展開エラー: {0}")]
    Extract(#[from] ExtractError),
}

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("ディレクトリが存在しません: {0}")]
    DirectoryNotFound(PathBuf),
    
    #[error("アクセス権限がありません: {0}")]
    PermissionDenied(PathBuf),
}

#[derive(Debug, thiserror::Error)]
pub enum IntegrityError {
    #[error("チェックサムが一致しません")]
    ChecksumMismatch,
    
    #[error("アーカイブファイルが破損しています")]
    CorruptedArchive,
    
    #[error("サポートされていないバージョンです: {0}")]
    UnsupportedVersion(u32),
}
```

### エラー処理戦略

1. **回復可能なエラー**: ログに記録し、ユーザーに継続/中止を確認
2. **回復不可能なエラー**: エラーメッセージを表示して即座に終了
3. **部分的な失敗**: 成功した処理の統計を表示し、失敗した項目をリスト化

## テスト戦略

### 単体テスト

各コンポーネントの機能を個別にテストします。

- **ファイルスキャナー**: 様々なディレクトリ構造のスキャン
- **圧縮エンジン**: 圧縮/解凍の正確性、圧縮済みファイルの検出
- **重複排除エンジン**: ハッシュ計算、重複検出
- **アーカイブライター/リーダー**: ファイル形式の読み書き

### 統合テスト

エンドツーエンドのシナリオをテストします。

1. **基本的なアーカイブと展開**
   - 単一ファイルのアーカイブと展開
   - ディレクトリ構造のアーカイブと展開
   
2. **重複排除のテスト**
   - 同一ファイルが複数存在する場合
   - 異なるパスに同じ内容のファイルが存在する場合

3. **属性の保存と復元**
   - パーミッションの復元
   - タイムスタンプの復元

4. **エラーケース**
   - 破損したアーカイブファイル
   - 存在しないディレクトリ
   - ディスク容量不足

### パフォーマンステスト

- 大量のファイル（10,000+）のアーカイブ
- 大きなファイル（1GB+）のアーカイブ
- 圧縮率と処理速度の測定

## 依存ライブラリ

```toml
[dependencies]
clap = { version = "4.5", features = ["derive"] }  # CLIパーサー
zstd = "0.13"  # Zstandard圧縮
sha2 = "0.10"  # SHA-256ハッシュ
thiserror = "1.0"  # エラー型定義
bincode = "1.3"  # シリアライゼーション
walkdir = "2.5"  # ディレクトリ走査
filetime = "0.2"  # タイムスタンプ操作
indicatif = "0.17"  # プログレスバー

[dev-dependencies]
tempfile = "3.10"  # テスト用一時ファイル
```

## 実装の考慮事項

### パフォーマンス最適化

1. **並列処理**: 
   - ファイルのハッシュ計算を並列化（Rayon使用）
   - 圧縮処理を並列化

2. **メモリ効率**:
   - 大きなファイルはストリーミング処理
   - バッファサイズの最適化（64KB - 1MB）

3. **I/O最適化**:
   - BufReader/BufWriterの使用
   - mmap（メモリマップドファイル）の検討

### セキュリティ考慮事項

1. **パストラバーサル攻撃の防止**: 展開時に相対パスを検証
2. **シンボリックリンク攻撃の防止**: リンク先の検証
3. **リソース枯渇攻撃の防止**: ファイルサイズとエントリ数の制限

### クロスプラットフォーム対応

- Linux/Unix系システムを主要ターゲットとする
- Windows対応は将来的な拡張として考慮
- ファイル属性の取得/設定はプラットフォーム固有のコードを分離

## 設計上の決定事項

### 1. 圧縮アルゴリズムの選択: Zstandard

**理由**:
- 高い圧縮率（gzipより20-30%向上）
- 高速な圧縮/解凍速度
- 調整可能な圧縮レベル（1-22）
- Rustの成熟したライブラリが存在

### 2. ハッシュアルゴリズムの選択: SHA-256

**理由**:
- 衝突耐性が高い
- 広く使用されている標準
- Rustの標準的なライブラリでサポート

### 3. アーカイブファイル形式: カスタムバイナリ形式

**理由**:
- 重複排除機能に最適化
- メタデータとコンテンツの分離
- 効率的なランダムアクセス

### 4. エラー処理: thiserrorクレート

**理由**:
- 型安全なエラー処理
- エラーチェーンのサポート
- 日本語エラーメッセージの実装が容易
