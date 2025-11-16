//! エラー型定義
//!
//! このモジュールは、アプリケーション全体で使用されるエラー型を定義します。
//! thiserrorクレートを使用して、型安全なエラー処理を実現しています。

use std::path::PathBuf;
use thiserror::Error;

/// アプリケーションエラー
///
/// すべてのエラー型を統合するトップレベルのエラー型です。
#[derive(Debug, Error)]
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

impl<W> From<std::io::IntoInnerError<W>> for AppError {
    fn from(err: std::io::IntoInnerError<W>) -> Self {
        AppError::Io(err.into())
    }
}

/// スキャンエラー
///
/// ファイルシステムのスキャン中に発生するエラーです。
#[derive(Debug, Error)]
pub enum ScanError {
    #[error("ディレクトリが存在しません: {0}")]
    DirectoryNotFound(PathBuf),

    #[error("アクセス権限がありません: {0}")]
    PermissionDenied(PathBuf),

    #[error("メタデータの取得に失敗しました: {0}")]
    MetadataError(PathBuf),
}

/// 圧縮エラー
///
/// ファイルの圧縮または解凍中に発生するエラーです。
#[derive(Debug, Error)]
pub enum CompressionError {
    #[error("圧縮に失敗しました: {0}")]
    CompressionFailed(String),

    #[error("解凍に失敗しました: {0}")]
    DecompressionFailed(String),

    #[error("ファイルの読み込みに失敗しました: {0}")]
    FileReadError(#[from] std::io::Error),
}

/// 整合性エラー
///
/// アーカイブファイルの整合性検証中に発生するエラーです。
#[derive(Debug, Error)]
pub enum IntegrityError {
    #[error("チェックサムが一致しません")]
    ChecksumMismatch,

    #[error("アーカイブファイルが破損しています")]
    CorruptedArchive,

    #[error("サポートされていないバージョンです: {0}")]
    UnsupportedVersion(u32),

    #[error("無効なマジックナンバーです")]
    InvalidMagicNumber,
}

/// 展開エラー
///
/// アーカイブの展開中に発生するエラーです。
/// セキュリティ関連のエラーも含みます。
#[derive(Debug, Error)]
pub enum ExtractError {
    #[error("展開先ディレクトリの作成に失敗しました: {0}")]
    DirectoryCreationFailed(PathBuf),

    #[error("ファイルの復元に失敗しました: {0}")]
    FileRestorationFailed(PathBuf),

    #[error("メタデータの復元に失敗しました: {0}")]
    MetadataRestorationFailed(PathBuf),

    #[error("パストラバーサル攻撃を検出しました: {0}")]
    PathTraversalDetected(PathBuf),

    #[error("絶対パスは許可されていません: {0}")]
    AbsolutePathNotAllowed(PathBuf),

    #[error("シンボリックリンクのターゲットが展開先ディレクトリ外を指しています: {0}")]
    SymlinkTargetOutsideDestination(PathBuf),

    #[error("アーカイブファイルサイズが制限を超えています: {0} バイト (最大: {1} バイト)")]
    ArchiveSizeExceeded(u64, u64),

    #[error("エントリ数が制限を超えています: {0} (最大: {1})")]
    EntryCountExceeded(u64, u64),

    #[error("ファイルサイズが制限を超えています: {0} (最大: {1} バイト)")]
    FileSizeExceeded(PathBuf, u64),

    #[error("パスの長さが制限を超えています: {0} (最大: {1} 文字)")]
    PathLengthExceeded(PathBuf, usize),
}
