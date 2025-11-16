//! ファイルシステムスキャナー
//!
//! このモジュールは、ディレクトリを再帰的にスキャンし、
//! ファイルとディレクトリのメタデータを収集する機能を提供します。

use crate::error::ScanError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

/// ファイルまたはディレクトリのエントリ
///
/// スキャンされたファイルシステムエントリの情報を保持します。
/// パス、メタデータ、エントリタイプを含みます。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    /// 絶対パス
    pub path: PathBuf,
    /// ベースディレクトリからの相対パス
    pub relative_path: PathBuf,
    /// ファイルのメタデータ
    pub metadata: FileMetadata,
    /// エントリの種類
    pub entry_type: EntryType,
}

/// ファイルのメタデータ
///
/// ファイルの属性情報を保持します。
/// サイズ、パーミッション、タイムスタンプ、所有者情報を含みます。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMetadata {
    /// ファイルサイズ（バイト）
    pub size: u64,
    /// パーミッション（Unix形式）
    pub permissions: u32,
    /// 更新日時
    pub modified_time: SystemTime,
    /// 作成日時
    pub created_time: SystemTime,
    /// アクセス日時
    pub accessed_time: SystemTime,
    /// ユーザーID（Unix系のみ）
    pub uid: Option<u32>,
    /// グループID（Unix系のみ）
    pub gid: Option<u32>,
}

/// エントリの種類
///
/// ファイルシステムエントリのタイプを表します。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EntryType {
    /// 通常のファイル
    File,
    /// ディレクトリ
    Directory,
    /// シンボリックリンク
    Symlink {
        /// リンク先のパス
        target: PathBuf,
    },
}

/// ファイルスキャナー
///
/// ディレクトリを再帰的にスキャンし、ファイルとディレクトリの
/// メタデータを収集します。
pub struct Scanner;

impl Scanner {
    /// ディレクトリを再帰的にスキャンし、すべてのエントリを返す
    ///
    /// # 引数
    ///
    /// * `path` - スキャン対象のディレクトリパス
    ///
    /// # 戻り値
    ///
    /// スキャンされたすべてのエントリのベクタ
    ///
    /// # エラー
    ///
    /// - ディレクトリが存在しない場合
    /// - アクセス権限がない場合
    /// - メタデータの取得に失敗した場合
    ///
    /// # 例
    ///
    /// ```no_run
    /// use file_archiver::scanner::Scanner;
    /// use std::path::Path;
    ///
    /// let entries = Scanner::scan_directory(Path::new("/path/to/dir"))
    ///     .expect("スキャンに失敗");
    /// println!("{}個のエントリを検出", entries.len());
    /// ```
    pub fn scan_directory(path: &Path) -> Result<Vec<FileEntry>, ScanError> {
        // ディレクトリの存在確認
        if !path.exists() {
            return Err(ScanError::DirectoryNotFound(path.to_path_buf()));
        }

        if !path.is_dir() {
            return Err(ScanError::DirectoryNotFound(path.to_path_buf()));
        }

        let mut entries = Vec::new();
        let base_path = path.canonicalize().map_err(|_| {
            ScanError::PermissionDenied(path.to_path_buf())
        })?;

        // walkdirを使用してディレクトリを再帰的にスキャン
        for entry in WalkDir::new(&base_path).follow_links(false) {
            let entry = entry.map_err(|e| {
                ScanError::PermissionDenied(e.path().unwrap_or(path).to_path_buf())
            })?;

            let entry_path = entry.path();
            
            // 相対パスを計算
            let relative_path = entry_path
                .strip_prefix(&base_path)
                .unwrap_or(entry_path)
                .to_path_buf();

            // メタデータを取得
            let metadata = Self::extract_metadata(entry_path)?;
            
            // エントリタイプを判定
            let entry_type = Self::determine_entry_type(entry_path)?;

            entries.push(FileEntry {
                path: entry_path.to_path_buf(),
                relative_path,
                metadata,
                entry_type,
            });
        }

        Ok(entries)
    }

    /// ファイルのメタデータを抽出
    ///
    /// ファイルまたはディレクトリのメタデータ（サイズ、パーミッション、
    /// タイムスタンプ、所有者情報）を取得します。
    fn extract_metadata(path: &Path) -> Result<FileMetadata, ScanError> {
        let metadata = fs::symlink_metadata(path).map_err(|_| {
            ScanError::MetadataError(path.to_path_buf())
        })?;

        let size = metadata.len();
        let permissions = metadata.permissions().mode();
        
        let modified_time = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let accessed_time = metadata.accessed().unwrap_or(SystemTime::UNIX_EPOCH);
        
        // created_timeはLinuxでは正確でない場合があるが、利用可能な場合は取得
        let created_time = metadata.created().unwrap_or(modified_time);

        // Unix固有の属性を取得
        let uid = Some(metadata.uid());
        let gid = Some(metadata.gid());

        Ok(FileMetadata {
            size,
            permissions,
            modified_time,
            created_time,
            accessed_time,
            uid,
            gid,
        })
    }

    /// エントリの種類を判定
    ///
    /// ファイル、ディレクトリ、シンボリックリンクのいずれかを判定します。
    /// シンボリックリンクの場合は、リンク先のパスも取得します。
    fn determine_entry_type(path: &Path) -> Result<EntryType, ScanError> {
        let metadata = fs::symlink_metadata(path).map_err(|_| {
            ScanError::MetadataError(path.to_path_buf())
        })?;

        if metadata.is_symlink() {
            let target = fs::read_link(path).map_err(|_| {
                ScanError::MetadataError(path.to_path_buf())
            })?;
            Ok(EntryType::Symlink { target })
        } else if metadata.is_dir() {
            Ok(EntryType::Directory)
        } else {
            Ok(EntryType::File)
        }
    }
}

