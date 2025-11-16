//! アーカイブ展開エンジン
//!
//! このモジュールは、アーカイブファイルからファイルとディレクトリを
//! 復元する機能を提供します。

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use crate::archive_reader::ArchiveReader;
use crate::compressor::Compressor;
use crate::error::ExtractError;
use crate::scanner::EntryType;
use crate::security::SecurityConfig;
use crate::types::ContentId;

/// 展開統計情報
///
/// アーカイブ展開の結果を保持します。
#[derive(Debug, Clone)]
pub struct ExtractionStats {
    /// 展開したファイル数
    pub files_extracted: usize,
    /// 作成したディレクトリ数
    pub directories_created: usize,
    /// 展開した合計サイズ（バイト）
    pub total_size: u64,
}

/// 展開エンジン
///
/// アーカイブファイルを読み込み、ファイルとディレクトリを復元します。
/// セキュリティ検証とメタデータの復元も行います。
pub struct Extractor {
    decompressor: Compressor,
    security_config: SecurityConfig,
}

impl Extractor {
    /// 新しい展開エンジンを作成
    ///
    /// デフォルトのセキュリティ設定を使用します。
    pub fn new() -> Self {
        Self {
            decompressor: Compressor::default(),
            security_config: SecurityConfig::default(),
        }
    }

    /// カスタムセキュリティ設定で展開エンジンを作成
    pub fn with_security_config(security_config: SecurityConfig) -> Self {
        Self {
            decompressor: Compressor::default(),
            security_config,
        }
    }

    /// アーカイブを展開
    ///
    /// アーカイブファイルを読み込み、すべてのファイルとディレクトリを
    /// 展開先ディレクトリに復元します。
    ///
    /// # 処理フロー
    ///
    /// 1. アーカイブファイルのサイズとエントリ数を検証
    /// 2. アーカイブの整合性を検証
    /// 3. ディレクトリ構造を再作成
    /// 4. ファイルを復元（重複排除されたファイルも正しく復元）
    /// 5. メタデータ（パーミッション、タイムスタンプ）を復元
    ///
    /// # 引数
    ///
    /// * `archive_path` - 展開するアーカイブファイルのパス
    /// * `dest_dir` - 展開先のディレクトリ
    ///
    /// # 戻り値
    ///
    /// 展開統計情報（ファイル数、ディレクトリ数、合計サイズ）
    ///
    /// # エラー
    ///
    /// - アーカイブファイルが存在しない場合
    /// - 整合性検証に失敗した場合
    /// - セキュリティ検証に失敗した場合
    /// - ファイルの復元に失敗した場合
    pub fn extract(
        &self,
        archive_path: &Path,
        dest_dir: &Path,
    ) -> Result<ExtractionStats, crate::error::AppError> {
        // アーカイブファイルサイズを検証
        let archive_metadata = fs::metadata(archive_path)?;
        self.security_config
            .validate_archive_size(archive_metadata.len())?;

        // アーカイブリーダーを開く
        let mut reader = ArchiveReader::open(archive_path)?;

        // エントリ数を検証
        self.security_config
            .validate_entry_count(reader.header().entry_count)?;

        // 整合性を検証
        reader.verify_integrity()?;

        // 展開先ディレクトリを作成
        if !dest_dir.exists() {
            fs::create_dir_all(dest_dir).map_err(|_| {
                ExtractError::DirectoryCreationFailed(dest_dir.to_path_buf())
            })?;
        }

        let mut stats = ExtractionStats {
            files_extracted: 0,
            directories_created: 0,
            total_size: 0,
        };

        // エントリを取得
        let entries = reader.get_entries().to_vec();

        // コンテンツIDごとにデータをキャッシュ（重複ファイル対応）
        let mut content_cache: std::collections::HashMap<ContentId, Vec<u8>> =
            std::collections::HashMap::new();

        // エントリを処理
        for entry in entries {
            // セキュリティ検証: パストラバーサル、絶対パス、パス長
            self.security_config
                .validate_path(&entry.relative_path, dest_dir)?;

            let dest_path = dest_dir.join(&entry.relative_path);

            match &entry.entry_type {
                EntryType::Directory => {
                    // ディレクトリを作成
                    if !dest_path.exists() {
                        fs::create_dir_all(&dest_path).map_err(|_| {
                            ExtractError::DirectoryCreationFailed(dest_path.clone())
                        })?;
                    }
                    // ディレクトリエントリを処理したらカウント（既存かどうかに関わらず）
                    stats.directories_created += 1;

                    // メタデータを復元
                    self.restore_metadata(&dest_path, &entry.metadata)?;
                }
                EntryType::File => {
                    // 親ディレクトリを作成
                    if let Some(parent) = dest_path.parent() {
                        if !parent.exists() {
                            fs::create_dir_all(parent).map_err(|_| {
                                ExtractError::DirectoryCreationFailed(parent.to_path_buf())
                            })?;
                        }
                    }

                    // コンテンツIDを取得
                    let content_id = entry.content_id.ok_or_else(|| {
                        std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "ファイルエントリにContentIdがありません",
                        )
                    })?;

                    // コンテンツを取得（キャッシュから、またはアーカイブから読み込む）
                    let data = if let Some(cached_data) = content_cache.get(&content_id) {
                        cached_data.clone()
                    } else {
                        let compressed_data = reader.read_content(content_id)?;
                        
                        // 圧縮されているか確認（メタデータから判定）
                        // アーカイブライターが圧縮フラグを保存しているが、
                        // ここでは解凍を試みて、失敗したら元のデータを使用する
                        let data = match self.decompressor.decompress(&compressed_data) {
                            Ok(decompressed) => decompressed,
                            Err(_) => compressed_data, // 圧縮されていない場合
                        };

                        // キャッシュに保存
                        content_cache.insert(content_id, data.clone());
                        data
                    };

                    // ファイルサイズを検証
                    self.security_config
                        .validate_file_size(&entry.relative_path, data.len() as u64)?;

                    // ダイジェストを検証
                    if let Some(expected_digest) = entry.digest {
                        use sha2::{Digest as Sha2Digest, Sha256};
                        let mut hasher = Sha256::new();
                        hasher.update(&data);
                        let calculated_digest: [u8; 32] = hasher.finalize().into();

                        if calculated_digest != expected_digest {
                            return Err(crate::error::IntegrityError::ChecksumMismatch.into());
                        }
                    }

                    // ファイルを復元
                    self.restore_file(&entry, &data, &dest_path)?;

                    stats.files_extracted += 1;
                    stats.total_size += data.len() as u64;
                }
                EntryType::Symlink { target } => {
                    // シンボリックリンクのターゲットを検証
                    self.security_config
                        .validate_symlink_target(&dest_path, target, dest_dir)?;

                    // 親ディレクトリを作成
                    if let Some(parent) = dest_path.parent() {
                        if !parent.exists() {
                            fs::create_dir_all(parent).map_err(|_| {
                                ExtractError::DirectoryCreationFailed(parent.to_path_buf())
                            })?;
                        }
                    }

                    // シンボリックリンクを作成
                    #[cfg(unix)]
                    {
                        std::os::unix::fs::symlink(target, &dest_path).map_err(|_| {
                            ExtractError::FileRestorationFailed(dest_path.clone())
                        })?;
                    }

                    #[cfg(not(unix))]
                    {
                        // Windows等では警告を出すのみ
                        eprintln!(
                            "警告: シンボリックリンクはこのプラットフォームではサポートされていません: {:?}",
                            dest_path
                        );
                    }
                }
            }
        }

        Ok(stats)
    }

    /// ファイルを復元
    fn restore_file(
        &self,
        entry: &crate::types::ArchiveEntry,
        data: &[u8],
        dest_path: &Path,
    ) -> Result<(), crate::error::AppError> {
        // ファイルを書き込む
        let mut file = File::create(dest_path)
            .map_err(|_| ExtractError::FileRestorationFailed(dest_path.to_path_buf()))?;

        file.write_all(data)
            .map_err(|_| ExtractError::FileRestorationFailed(dest_path.to_path_buf()))?;

        // メタデータを復元
        self.restore_metadata(dest_path, &entry.metadata)?;

        Ok(())
    }

    /// メタデータを復元
    ///
    /// ファイルまたはディレクトリのメタデータ（パーミッション、タイムスタンプ、
    /// 所有者情報）を復元します。
    ///
    /// # 注意
    ///
    /// - UID/GIDの復元にはroot権限が必要です
    /// - Windowsではパーミッションの復元が制限されます
    fn restore_metadata(
        &self,
        path: &Path,
        metadata: &crate::scanner::FileMetadata,
    ) -> Result<(), crate::error::AppError> {
        // パーミッションを復元（Unix系のみ）
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let permissions = std::fs::Permissions::from_mode(metadata.permissions);
            fs::set_permissions(path, permissions).map_err(|_| {
                ExtractError::MetadataRestorationFailed(path.to_path_buf())
            })?;
        }

        // タイムスタンプを復元
        filetime::set_file_mtime(
            path,
            filetime::FileTime::from_system_time(metadata.modified_time),
        )
        .map_err(|_| ExtractError::MetadataRestorationFailed(path.to_path_buf()))?;

        // アクセス時刻を復元
        filetime::set_file_atime(
            path,
            filetime::FileTime::from_system_time(metadata.accessed_time),
        )
        .map_err(|_| ExtractError::MetadataRestorationFailed(path.to_path_buf()))?;

        // UID/GIDを復元（Unix系のみ、root権限が必要）
        #[cfg(unix)]
        {
            if let (Some(uid), Some(gid)) = (metadata.uid, metadata.gid) {
                // chown関数はnightlyまたは外部クレートが必要なため、
                // ここではスキップするか、nix crateを使用する
                // 簡易実装として、エラーを無視する
                let _ = std::process::Command::new("chown")
                    .arg(format!("{}:{}", uid, gid))
                    .arg(path)
                    .output();
            }
        }

        Ok(())
    }
}

impl Default for Extractor {
    fn default() -> Self {
        Self::new()
    }
}
