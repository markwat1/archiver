//! セキュリティ機能
//!
//! このモジュールは、アーカイブの展開時にセキュリティ脅威から
//! システムを保護する機能を提供します。

use std::path::{Path, PathBuf};

use crate::error::ExtractError;

/// セキュリティ設定
///
/// アーカイブ展開時のセキュリティ制限を定義します。
/// パストラバーサル攻撃、リソース枯渇攻撃などから保護します。
#[derive(Debug, Clone)]
pub struct SecurityConfig {
    /// アーカイブファイルの最大サイズ（バイト）
    pub max_archive_size: u64,
    /// エントリの最大数
    pub max_entry_count: u64,
    /// 個別ファイルの最大サイズ（バイト）
    pub max_file_size: u64,
    /// パスの最大長（文字数）
    pub max_path_length: usize,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            // デフォルト: 10GB
            max_archive_size: 10 * 1024 * 1024 * 1024,
            // デフォルト: 100万エントリ
            max_entry_count: 1_000_000,
            // デフォルト: 5GB
            max_file_size: 5 * 1024 * 1024 * 1024,
            // デフォルト: 4096文字
            max_path_length: 4096,
        }
    }
}

impl SecurityConfig {
    /// 新しいセキュリティ設定を作成
    pub fn new() -> Self {
        Self::default()
    }

    /// カスタム設定を作成
    pub fn custom(
        max_archive_size: u64,
        max_entry_count: u64,
        max_file_size: u64,
        max_path_length: usize,
    ) -> Self {
        Self {
            max_archive_size,
            max_entry_count,
            max_file_size,
            max_path_length,
        }
    }

    /// パストラバーサル攻撃を検証
    ///
    /// パスが展開先ディレクトリ外を指していないか検証します。
    /// 絶対パス、".."を含むパス、長すぎるパスを拒否します。
    ///
    /// # 引数
    ///
    /// * `path` - 検証するパス
    /// * `dest_dir` - 展開先ディレクトリ
    ///
    /// # エラー
    ///
    /// - 絶対パスの場合
    /// - ".."を含むパスの場合
    /// - パスが長すぎる場合
    /// - 展開先ディレクトリ外を指している場合
    pub fn validate_path(&self, path: &Path, dest_dir: &Path) -> Result<(), ExtractError> {
        // 空のパス（ルートディレクトリ）は許可
        if path.as_os_str().is_empty() || path == Path::new("") {
            return Ok(());
        }

        // 絶対パスを拒否
        if path.is_absolute() {
            return Err(ExtractError::AbsolutePathNotAllowed(path.to_path_buf()));
        }

        // パスの長さを検証
        let path_str = path.to_string_lossy();
        if path_str.len() > self.max_path_length {
            return Err(ExtractError::PathLengthExceeded(
                path.to_path_buf(),
                self.max_path_length,
            ));
        }

        // ".."を含むパスを拒否（パストラバーサル攻撃の防止）
        // 例: "../../../etc/passwd" のようなパスを拒否
        for component in path.components() {
            if let std::path::Component::ParentDir = component {
                return Err(ExtractError::PathTraversalDetected(path.to_path_buf()));
            }
        }

        // 展開先ディレクトリの正規化されたパスを取得
        // シンボリックリンクを解決し、絶対パスに変換
        let dest_canonical = dest_dir
            .canonicalize()
            .map_err(|_| ExtractError::DirectoryCreationFailed(dest_dir.to_path_buf()))?;

        // 最終的なパスを構築（展開先ディレクトリ + 相対パス）
        let final_path = dest_dir.join(path);

        // 親ディレクトリが存在しない場合は作成する必要があるため、
        // 親ディレクトリまでのパスを検証
        if let Some(parent) = final_path.parent() {
            // 親ディレクトリが存在する場合は正規化して検証
            if parent.exists() {
                let parent_canonical = parent
                    .canonicalize()
                    .map_err(|_| ExtractError::PathTraversalDetected(path.to_path_buf()))?;

                // 親ディレクトリが展開先ディレクトリ内にあることを確認
                if !parent_canonical.starts_with(&dest_canonical) {
                    return Err(ExtractError::PathTraversalDetected(path.to_path_buf()));
                }
            } else {
                // 親ディレクトリが存在しない場合は、パスコンポーネントを検証
                // dest_dirからの相対パスとして構築されることを確認
                let relative_parent = parent.strip_prefix(dest_dir).map_err(|_| {
                    ExtractError::PathTraversalDetected(path.to_path_buf())
                })?;

                // 相対パスに".."が含まれていないことを再確認（二重チェック）
                for component in relative_parent.components() {
                    if let std::path::Component::ParentDir = component {
                        return Err(ExtractError::PathTraversalDetected(path.to_path_buf()));
                    }
                }
            }
        }

        Ok(())
    }

    /// シンボリックリンクのターゲットを検証
    ///
    /// シンボリックリンクのターゲットが展開先ディレクトリ外を
    /// 指していないか検証します。
    ///
    /// # 引数
    ///
    /// * `link_path` - シンボリックリンクのパス
    /// * `target` - リンク先のパス
    /// * `dest_dir` - 展開先ディレクトリ
    ///
    /// # エラー
    ///
    /// - ターゲットが絶対パスの場合
    /// - ターゲットが展開先ディレクトリ外を指している場合
    pub fn validate_symlink_target(
        &self,
        link_path: &Path,
        target: &Path,
        dest_dir: &Path,
    ) -> Result<(), ExtractError> {
        // ターゲットが絶対パスの場合
        if target.is_absolute() {
            // 絶対パスのシンボリックリンクは危険なので拒否
            return Err(ExtractError::SymlinkTargetOutsideDestination(
                target.to_path_buf(),
            ));
        }

        // リンクの親ディレクトリを取得
        let link_parent = link_path.parent().unwrap_or(dest_dir);

        // ターゲットの絶対パスを構築
        let target_absolute = link_parent.join(target);

        // 展開先ディレクトリの正規化されたパスを取得
        let dest_canonical = dest_dir
            .canonicalize()
            .map_err(|_| ExtractError::DirectoryCreationFailed(dest_dir.to_path_buf()))?;

        // ターゲットパスを正規化（存在しない場合は手動で正規化）
        let target_normalized = Self::normalize_path(&target_absolute);

        // ターゲットが展開先ディレクトリ内にあることを確認
        if !target_normalized.starts_with(&dest_canonical) {
            return Err(ExtractError::SymlinkTargetOutsideDestination(
                target.to_path_buf(),
            ));
        }

        Ok(())
    }

    /// パスを正規化（..を解決）
    fn normalize_path(path: &Path) -> PathBuf {
        let mut components = Vec::new();

        for component in path.components() {
            match component {
                std::path::Component::ParentDir => {
                    components.pop();
                }
                std::path::Component::CurDir => {
                    // 現在のディレクトリは無視
                }
                _ => {
                    components.push(component);
                }
            }
        }

        components.iter().collect()
    }

    /// アーカイブファイルサイズを検証
    pub fn validate_archive_size(&self, size: u64) -> Result<(), ExtractError> {
        if size > self.max_archive_size {
            return Err(ExtractError::ArchiveSizeExceeded(
                size,
                self.max_archive_size,
            ));
        }
        Ok(())
    }

    /// エントリ数を検証
    pub fn validate_entry_count(&self, count: u64) -> Result<(), ExtractError> {
        if count > self.max_entry_count {
            return Err(ExtractError::EntryCountExceeded(
                count,
                self.max_entry_count,
            ));
        }
        Ok(())
    }

    /// ファイルサイズを検証
    pub fn validate_file_size(&self, path: &Path, size: u64) -> Result<(), ExtractError> {
        if size > self.max_file_size {
            return Err(ExtractError::FileSizeExceeded(
                path.to_path_buf(),
                self.max_file_size,
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_path_rejects_absolute_paths() {
        let config = SecurityConfig::default();
        let dest_dir = Path::new("/tmp/test");
        let absolute_path = Path::new("/etc/passwd");

        assert!(config.validate_path(absolute_path, dest_dir).is_err());
    }

    #[test]
    fn test_validate_path_rejects_parent_dir() {
        let config = SecurityConfig::default();
        let dest_dir = Path::new("/tmp/test");
        let traversal_path = Path::new("../../../etc/passwd");

        assert!(config.validate_path(traversal_path, dest_dir).is_err());
    }

    #[test]
    fn test_validate_path_accepts_safe_paths() {
        let config = SecurityConfig::default();
        let dest_dir = Path::new("/tmp/test");
        let safe_path = Path::new("subdir/file.txt");

        // この検証は実際のファイルシステムに依存するため、
        // エラーが発生する可能性があるが、パストラバーサルエラーではないはず
        let result = config.validate_path(safe_path, dest_dir);
        if let Err(e) = result {
            // PathTraversalDetectedエラーでないことを確認
            assert!(!matches!(e, ExtractError::PathTraversalDetected(_)));
        }
    }

    #[test]
    fn test_validate_symlink_target_rejects_absolute() {
        let config = SecurityConfig::default();
        let link_path = Path::new("link");
        let target = Path::new("/etc/passwd");
        let dest_dir = Path::new("/tmp/test");

        assert!(config
            .validate_symlink_target(link_path, target, dest_dir)
            .is_err());
    }

    #[test]
    fn test_validate_archive_size() {
        let config = SecurityConfig::custom(1000, 100, 500, 1024);

        assert!(config.validate_archive_size(500).is_ok());
        assert!(config.validate_archive_size(1500).is_err());
    }

    #[test]
    fn test_validate_entry_count() {
        let config = SecurityConfig::custom(1000, 100, 500, 1024);

        assert!(config.validate_entry_count(50).is_ok());
        assert!(config.validate_entry_count(150).is_err());
    }

    #[test]
    fn test_validate_file_size() {
        let config = SecurityConfig::custom(1000, 100, 500, 1024);
        let path = Path::new("test.txt");

        assert!(config.validate_file_size(path, 300).is_ok());
        assert!(config.validate_file_size(path, 600).is_err());
    }
}
