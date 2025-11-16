//! アーカイブライター
//!
//! このモジュールは、カスタムバイナリ形式（.rarch）の
//! アーカイブファイルを作成する機能を提供します。

use crate::error::AppError;
use crate::types::{ArchiveEntry, ArchiveHeader, ArchiveStats, ContentId, Digest};
use sha2::{Digest as Sha2Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// コンテンツエントリ（一時保存用）
///
/// アーカイブに書き込む前に一時的にコンテンツを保持します。
struct ContentEntry {
    content_id: ContentId,
    data: Vec<u8>,
    digest: Digest,
    was_compressed: bool,
}

/// アーカイブライター
///
/// カスタムバイナリ形式のアーカイブファイルを作成します。
/// ヘッダー、コンテンツセクション、メタデータセクションの3部構成で
/// データを書き込みます。
pub struct ArchiveWriter {
    /// バッファ付きファイルライター
    file: BufWriter<File>,
    /// アーカイブファイルのパス
    file_path: PathBuf,
    /// アーカイブエントリのリスト
    entries: Vec<ArchiveEntry>,
    /// コンテンツエントリのリスト（書き込み前に一時保存）
    content_entries: Vec<ContentEntry>,
    /// ContentIdからコンテンツエントリのインデックスへのマッピング
    content_map: HashMap<ContentId, usize>,
}

impl ArchiveWriter {
    /// 新しいアーカイブファイルを作成
    ///
    /// # 引数
    ///
    /// * `path` - 作成するアーカイブファイルのパス
    ///
    /// # 戻り値
    ///
    /// 新しいアーカイブライターインスタンス
    ///
    /// # エラー
    ///
    /// - ファイルの作成に失敗した場合
    pub fn create(path: &Path) -> Result<Self, AppError> {
        let file = File::create(path)?;
        let file = BufWriter::new(file);
        
        Ok(Self {
            file,
            file_path: path.to_path_buf(),
            entries: Vec::new(),
            content_entries: Vec::new(),
            content_map: HashMap::new(),
        })
    }

    /// エントリとデータを追加
    ///
    /// アーカイブにエントリ（ファイル、ディレクトリ、シンボリックリンク）を追加します。
    /// ファイルの場合はデータも一緒に追加します。
    ///
    /// # 引数
    ///
    /// * `entry` - 追加するアーカイブエントリ
    /// * `data` - ファイルデータ（ファイルの場合のみ）
    ///
    /// # エラー
    ///
    /// - データの書き込みに失敗した場合
    pub fn add_entry(
        &mut self,
        entry: ArchiveEntry,
        data: Option<&[u8]>,
    ) -> Result<(), AppError> {
        // データがある場合（ファイルの場合）、コンテンツエントリに追加
        if let Some(data) = data {
            if let Some(content_id) = entry.content_id {
                // まだ追加されていないコンテンツIDの場合のみ追加
                if !self.content_map.contains_key(&content_id) {
                    let digest = entry.digest.unwrap_or_else(|| {
                        let mut hasher = Sha256::new();
                        hasher.update(data);
                        hasher.finalize().into()
                    });
                    
                    let content_entry = ContentEntry {
                        content_id,
                        data: data.to_vec(),
                        digest,
                        was_compressed: true, // 圧縮済みと仮定
                    };
                    
                    let index = self.content_entries.len();
                    self.content_entries.push(content_entry);
                    self.content_map.insert(content_id, index);
                }
            }
        }
        
        self.entries.push(entry);
        
        Ok(())
    }

    /// アーカイブを完成させる
    ///
    /// すべてのエントリとデータを書き込み、ヘッダーとチェックサムを計算して
    /// アーカイブファイルを完成させます。
    ///
    /// # 処理フロー
    ///
    /// 1. ヘッダー用のスペースを予約
    /// 2. コンテンツセクションを書き込む
    /// 3. メタデータセクションを書き込む
    /// 4. チェックサムを計算
    /// 5. ヘッダーを書き込む
    ///
    /// # 引数
    ///
    /// * `stats` - アーカイブ統計情報
    ///
    /// # 戻り値
    ///
    /// 完成したアーカイブの統計情報
    ///
    /// # エラー
    ///
    /// - ファイルの書き込みに失敗した場合
    /// - シリアライゼーションに失敗した場合
    pub fn finalize(mut self, stats: ArchiveStats) -> Result<ArchiveStats, AppError> {
        // ステップ1: ヘッダー用のスペースを予約（後で書き込む）
        let header_placeholder = vec![0u8; 256]; // 十分なスペースを確保
        self.file.write_all(&header_placeholder)?;
        let mut current_offset = header_placeholder.len() as u64;
        
        // ステップ2: コンテンツセクションを書き込む
        let mut content_offsets: HashMap<ContentId, u64> = HashMap::new();
        
        for content_entry in &self.content_entries {
            // ContentIdからオフセットへのマッピングを記録
            content_offsets.insert(content_entry.content_id, current_offset);
            
            // ContentIdを書き込む
            self.file.write_all(&content_entry.content_id.to_le_bytes())?;
            current_offset += 8;
            
            // データサイズを書き込む
            let data_size = content_entry.data.len() as u64;
            self.file.write_all(&data_size.to_le_bytes())?;
            current_offset += 8;
            
            // 圧縮フラグを書き込む
            let compressed_flag = if content_entry.was_compressed { 1u8 } else { 0u8 };
            self.file.write_all(&[compressed_flag])?;
            current_offset += 1;
            
            // ダイジェストを書き込む
            self.file.write_all(&content_entry.digest)?;
            current_offset += 32;
            
            // データを書き込む
            self.file.write_all(&content_entry.data)?;
            current_offset += data_size;
        }
        
        // ステップ3: メタデータオフセットを記録
        let metadata_offset = current_offset;
        
        // ステップ4: メタデータセクションを書き込む
        let metadata_bytes = bincode::serialize(&self.entries).map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("メタデータのシリアライズに失敗しました: {}", e),
            )
        })?;
        self.file.write_all(&metadata_bytes)?;
        
        // ステップ5: バッファをフラッシュ
        self.file.flush()?;
        
        // ステップ6: チェックサムを計算
        let checksum = self.calculate_checksum(metadata_offset)?;
        
        // ステップ7: ヘッダーを作成
        let header = ArchiveHeader::new(
            self.entries.len() as u64,
            metadata_offset,
            checksum,
        );
        
        // ステップ8: ヘッダーをシリアライズ
        let header_bytes = bincode::serialize(&header).map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("ヘッダーのシリアライズに失敗しました: {}", e),
            )
        })?;
        
        // ステップ9: ファイルの先頭に戻ってヘッダーを書き込む
        let mut file = self.file.into_inner()?;
        file.seek(SeekFrom::Start(0))?;
        file.write_all(&header_bytes)?;
        file.flush()?;
        
        Ok(stats)
    }
    
    /// アーカイブ全体のチェックサムを計算
    ///
    /// コンテンツセクションとメタデータセクションのSHA-256ハッシュを計算します。
    /// ヘッダーは除外されます。
    fn calculate_checksum(&mut self, _metadata_offset: u64) -> Result<Digest, AppError> {
        use std::io::Read;
        
        // バッファをフラッシュ
        self.file.flush()?;
        
        // ファイルを読み取りモードで開く
        let file = File::open(&self.file_path)?;
        let mut reader = std::io::BufReader::new(file);
        
        // ファイルの先頭に戻る（ヘッダープレースホルダーをスキップ）
        reader.seek(SeekFrom::Start(256))?;
        
        // ハッシャーを初期化
        let mut hasher = Sha256::new();
        
        // コンテンツセクションとメタデータセクションをハッシュ
        let mut buffer = vec![0u8; 8192];
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
        }
        
        Ok(hasher.finalize().into())
    }
}
