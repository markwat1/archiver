//! 共通型とデータ構造
//!
//! このモジュールは、アプリケーション全体で使用される
//! 共通の型とデータ構造を定義します。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::SystemTime;

use crate::scanner::{EntryType, FileMetadata};

/// SHA-256ダイジェスト（32バイト）
///
/// ファイルの同一性を確認するためのハッシュ値です。
pub type Digest = [u8; 32];

/// コンテンツID（重複排除用）
///
/// 重複排除エンジンが割り当てる一意の識別子です。
pub type ContentId = u64;

/// アーカイブエントリ
///
/// アーカイブファイルに保存されるエントリ情報です。
/// ファイル、ディレクトリ、シンボリックリンクの情報を含みます。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveEntry {
    /// ベースディレクトリからの相対パス
    pub relative_path: PathBuf,
    /// ファイルのメタデータ
    pub metadata: FileMetadata,
    /// エントリの種類
    pub entry_type: EntryType,
    /// コンテンツID（ファイルの場合のみ）
    pub content_id: Option<ContentId>,
    /// ダイジェスト（ファイルの場合のみ）
    pub digest: Option<Digest>,
}

/// アーカイブヘッダー
///
/// アーカイブファイルのヘッダー情報です。
/// マジックナンバー、バージョン、メタデータオフセット、チェックサムを含みます。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveHeader {
    /// マジックナンバー（"RARCH"）
    pub magic: [u8; 5],
    /// バージョン番号
    pub version: u32,
    /// 作成日時
    pub created_at: SystemTime,
    /// エントリ数
    pub entry_count: u64,
    /// メタデータセクションのオフセット
    pub metadata_offset: u64,
    /// アーカイブ全体のチェックサム
    pub checksum: Digest,
}

impl ArchiveHeader {
    /// 新しいアーカイブヘッダーを作成
    pub fn new(entry_count: u64, metadata_offset: u64, checksum: Digest) -> Self {
        Self {
            magic: *b"RARCH",
            version: 1,
            created_at: SystemTime::now(),
            entry_count,
            metadata_offset,
            checksum,
        }
    }

    /// マジックナンバーが正しいか検証
    pub fn verify_magic(&self) -> bool {
        &self.magic == b"RARCH"
    }
}

/// アーカイブ統計情報
///
/// アーカイブ作成の結果を保持します。
/// ファイル数、サイズ、圧縮率、重複排除効果を含みます。
#[derive(Debug, Clone)]
pub struct ArchiveStats {
    /// 処理したファイル数
    pub files_processed: usize,
    /// 処理したディレクトリ数
    pub directories_processed: usize,
    /// 元のサイズ（バイト）
    pub original_size: u64,
    /// 圧縮後のサイズ（バイト）
    pub compressed_size: u64,
    /// 重複排除により節約されたサイズ（バイト）
    pub dedup_saved_size: u64,
}

impl ArchiveStats {
    /// 圧縮率を計算（パーセント）
    pub fn compression_ratio(&self) -> f64 {
        if self.original_size == 0 {
            return 0.0;
        }
        (1.0 - (self.compressed_size as f64 / self.original_size as f64)) * 100.0
    }

    /// 重複排除による節約率を計算（パーセント）
    pub fn dedup_ratio(&self) -> f64 {
        if self.original_size == 0 {
            return 0.0;
        }
        (self.dedup_saved_size as f64 / self.original_size as f64) * 100.0
    }
}
