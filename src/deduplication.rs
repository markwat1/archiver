//! 重複排除エンジン
//!
//! このモジュールは、SHA-256ハッシュを使用してファイルの重複を検出し、
//! 同一内容のファイルを一度だけ保存する機能を提供します。

use crate::types::{ContentId, Digest};
use sha2::{Digest as Sha2Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

/// 重複排除結果
///
/// ファイルの重複排除処理の結果を保持します。
/// コンテンツID、重複フラグ、ダイジェストを含みます。
#[derive(Debug)]
pub struct DeduplicationResult {
    /// コンテンツID
    pub content_id: ContentId,
    /// 重複しているか
    pub is_duplicate: bool,
    /// ダイジェスト
    pub digest: Digest,
}

/// 重複排除エンジン
///
/// SHA-256ハッシュを使用してファイルの重複を検出し、
/// 同一内容のファイルを一度だけ保存します。
pub struct DeduplicationEngine {
    /// ダイジェストからコンテンツIDへのマッピング
    hash_map: HashMap<Digest, ContentId>,
    /// コンテンツIDからデータへのマッピング
    content_store: HashMap<ContentId, Vec<u8>>,
    /// 次のコンテンツID
    next_content_id: ContentId,
}

impl DeduplicationEngine {
    /// 新しい重複排除エンジンを作成
    ///
    /// # 例
    ///
    /// ```
    /// use file_archiver::deduplication::DeduplicationEngine;
    ///
    /// let mut engine = DeduplicationEngine::new();
    /// ```
    pub fn new() -> Self {
        Self {
            hash_map: HashMap::new(),
            content_store: HashMap::new(),
            next_content_id: 0,
        }
    }

    /// コンテンツを追加し、重複排除を実行
    ///
    /// データのSHA-256ハッシュを計算し、既に同じハッシュのデータが
    /// 存在する場合は既存のコンテンツIDを返します。
    /// 新しいデータの場合は、新しいコンテンツIDを割り当てて保存します。
    ///
    /// # 引数
    ///
    /// * `data` - 追加するデータ
    ///
    /// # 戻り値
    ///
    /// 重複排除結果（コンテンツID、重複フラグ、ダイジェスト）
    pub fn add_content(&mut self, data: Vec<u8>) -> DeduplicationResult {
        let digest = Self::calculate_digest(&data);

        // 既に同じダイジェストが存在するかチェック
        if let Some(&content_id) = self.hash_map.get(&digest) {
            // 重複している
            return DeduplicationResult {
                content_id,
                is_duplicate: true,
                digest,
            };
        }

        // 新しいコンテンツとして追加
        let content_id = self.next_content_id;
        self.next_content_id += 1;

        self.hash_map.insert(digest, content_id);
        self.content_store.insert(content_id, data);

        DeduplicationResult {
            content_id,
            is_duplicate: false,
            digest,
        }
    }

    /// コンテンツIDからデータを取得
    pub fn get_content(&self, content_id: ContentId) -> Option<&[u8]> {
        self.content_store.get(&content_id).map(|v| v.as_slice())
    }

    /// すべてのコンテンツIDとデータのペアを取得
    pub fn get_all_contents(&self) -> impl Iterator<Item = (ContentId, &[u8])> {
        self.content_store
            .iter()
            .map(|(&id, data)| (id, data.as_slice()))
    }

    /// SHA-256ダイジェストを計算
    ///
    /// データのSHA-256ハッシュを計算します。
    ///
    /// # 引数
    ///
    /// * `data` - ハッシュを計算するデータ
    ///
    /// # 戻り値
    ///
    /// 32バイトのSHA-256ダイジェスト
    pub fn calculate_digest(data: &[u8]) -> Digest {
        let mut hasher = Sha256::new();
        hasher.update(data);
        let result = hasher.finalize();
        
        let mut digest = [0u8; 32];
        digest.copy_from_slice(&result);
        digest
    }

    /// ファイルからストリーミングでSHA-256ダイジェストを計算（大きなファイル用）
    ///
    /// 100MB以上のファイルに対してメモリ効率的な処理を提供します。
    /// ファイルを1MBずつ読み込みながらハッシュを計算します。
    ///
    /// # 引数
    ///
    /// * `path` - ハッシュを計算するファイルのパス
    ///
    /// # 戻り値
    ///
    /// 32バイトのSHA-256ダイジェスト
    ///
    /// # エラー
    ///
    /// - ファイルの読み込みに失敗した場合
    pub fn calculate_digest_streaming(path: &Path) -> std::io::Result<Digest> {
        const BUFFER_SIZE: usize = 1024 * 1024; // 1MB バッファ
        
        let file = File::open(path)?;
        let mut reader = BufReader::with_capacity(BUFFER_SIZE, file);
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; BUFFER_SIZE];

        loop {
            let bytes_read = reader.read(&mut buffer)?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }

        let result = hasher.finalize();
        let mut digest = [0u8; 32];
        digest.copy_from_slice(&result);
        Ok(digest)
    }

    /// 重複排除により節約されたサイズを計算
    pub fn calculate_saved_size(&self) -> u64 {
        // この情報は外部で追跡する必要があるため、ここでは0を返す
        // 実際の節約サイズはアーカイバーコアで計算される
        0
    }
}

impl Default for DeduplicationEngine {
    fn default() -> Self {
        Self::new()
    }
}
