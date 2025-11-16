//! ファイル圧縮エンジン
//!
//! このモジュールは、Zstandard（zstd）アルゴリズムを使用した
//! ファイルの圧縮と解凍機能を提供します。

use crate::error::CompressionError;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

/// 圧縮結果
///
/// ファイル圧縮の結果を保持します。
/// 圧縮データ、元のサイズ、圧縮後のサイズ、圧縮フラグを含みます。
#[derive(Debug)]
pub struct CompressionResult {
    /// 圧縮されたデータ
    pub compressed_data: Vec<u8>,
    /// 元のサイズ
    pub original_size: u64,
    /// 圧縮後のサイズ
    pub compressed_size: u64,
    /// 圧縮が実行されたか
    pub was_compressed: bool,
}

/// 圧縮エンジン
///
/// Zstandard圧縮アルゴリズムを使用してファイルを圧縮・解凍します。
/// 圧縮レベルは1-22の範囲で指定可能で、高いレベルほど圧縮率が向上します。
pub struct Compressor {
    /// 圧縮レベル（1-22、デフォルトは19）
    pub(crate) compression_level: i32,
}

impl Compressor {
    /// 新しい圧縮エンジンを作成
    ///
    /// # 引数
    ///
    /// * `level` - 圧縮レベル（1-22）。範囲外の値は自動的にクランプされます。
    ///
    /// # 例
    ///
    /// ```
    /// use file_archiver::compressor::Compressor;
    ///
    /// let compressor = Compressor::new(19); // 高圧縮率
    /// ```
    pub fn new(level: i32) -> Self {
        Self {
            compression_level: level.clamp(1, 22),
        }
    }

    /// ファイルを圧縮
    ///
    /// ファイルが既に圧縮されている場合（zip、jpg、mp4など）は、
    /// 再圧縮せずに元のデータを返します。
    /// 大きなファイル（100MB以上）はストリーミング圧縮を使用します。
    ///
    /// # 引数
    ///
    /// * `path` - 圧縮するファイルのパス
    ///
    /// # 戻り値
    ///
    /// 圧縮結果（圧縮データ、サイズ情報、圧縮フラグ）
    ///
    /// # エラー
    ///
    /// - ファイルの読み込みに失敗した場合
    /// - 圧縮処理に失敗した場合
    pub fn compress_file(&self, path: &Path) -> Result<CompressionResult, CompressionError> {
        const LARGE_FILE_THRESHOLD: u64 = 100 * 1024 * 1024; // 100MB
        
        let metadata = std::fs::metadata(path)?;
        let original_size = metadata.len();

        // 圧縮済みファイルかチェック
        if Self::is_already_compressed(path) {
            // 圧縮済みファイルはそのまま読み込む
            let mut file = File::open(path)?;
            let mut data = Vec::new();
            file.read_to_end(&mut data)?;
            
            return Ok(CompressionResult {
                compressed_data: data,
                original_size,
                compressed_size: original_size,
                was_compressed: false,
            });
        }

        // 大きなファイルはストリーミング圧縮を使用
        if original_size >= LARGE_FILE_THRESHOLD {
            self.compress_file_streaming(path, original_size)
        } else {
            // 小さなファイルは一度にメモリに読み込む
            let mut file = File::open(path)?;
            let mut data = Vec::new();
            file.read_to_end(&mut data)?;

            // Zstandard圧縮を実行
            let compressed_data = zstd::encode_all(&data[..], self.compression_level)
                .map_err(|e| CompressionError::CompressionFailed(e.to_string()))?;

            let compressed_size = compressed_data.len() as u64;

            Ok(CompressionResult {
                compressed_data,
                original_size,
                compressed_size,
                was_compressed: true,
            })
        }
    }

    /// 大きなファイルをストリーミング圧縮（メモリ効率的）
    ///
    /// 100MB以上のファイルに対して、メモリ使用量を抑えながら
    /// ストリーミング方式で圧縮を実行します。
    fn compress_file_streaming(
        &self,
        path: &Path,
        original_size: u64,
    ) -> Result<CompressionResult, CompressionError> {
        const BUFFER_SIZE: usize = 1024 * 1024; // 1MB バッファ
        
        let file = File::open(path)?;
        let reader = BufReader::with_capacity(BUFFER_SIZE, file);
        
        // ストリーミング圧縮を実行
        let compressed_data = zstd::stream::encode_all(reader, self.compression_level)
            .map_err(|e| CompressionError::CompressionFailed(e.to_string()))?;

        let compressed_size = compressed_data.len() as u64;

        Ok(CompressionResult {
            compressed_data,
            original_size,
            compressed_size,
            was_compressed: true,
        })
    }

    /// データを解凍
    ///
    /// Zstandard圧縮されたデータを解凍します。
    ///
    /// # 引数
    ///
    /// * `data` - 圧縮されたデータ
    ///
    /// # 戻り値
    ///
    /// 解凍されたデータ
    ///
    /// # エラー
    ///
    /// - 解凍処理に失敗した場合
    pub fn decompress(&self, data: &[u8]) -> Result<Vec<u8>, CompressionError> {
        zstd::decode_all(data)
            .map_err(|e| CompressionError::DecompressionFailed(e.to_string()))
    }

    /// ファイルが既に圧縮されているか判定
    ///
    /// ファイル拡張子とマジックナンバーを使用して、
    /// ファイルが既に圧縮されているかを判定します。
    ///
    /// # 判定対象
    ///
    /// - アーカイブ形式: zip, gz, bz2, xz, 7z, rar, tar
    /// - 画像形式: jpg, png, gif, webp
    /// - 動画形式: mp4, mkv, avi, mov
    /// - 音声形式: mp3, aac, ogg, flac
    /// - ドキュメント形式: pdf, docx, xlsx
    ///
    /// # 引数
    ///
    /// * `path` - 判定するファイルのパス
    ///
    /// # 戻り値
    ///
    /// 既に圧縮されている場合は`true`、そうでない場合は`false`
    pub fn is_already_compressed(path: &Path) -> bool {
        // 拡張子でチェック
        if let Some(ext) = path.extension() {
            let ext_str = ext.to_string_lossy().to_lowercase();
            match ext_str.as_str() {
                // アーカイブ形式
                "zip" | "gz" | "bz2" | "xz" | "7z" | "rar" | "tar" | "tgz" | "tbz2" | "txz" => {
                    return true
                }
                // 画像形式
                "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" => return true,
                // 動画形式
                "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" => return true,
                // 音声形式
                "mp3" | "aac" | "ogg" | "flac" | "m4a" | "wma" | "opus" => return true,
                // ドキュメント形式（一部圧縮済み）
                "pdf" | "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" => return true,
                _ => {}
            }
        }

        // マジックナンバーでチェック
        if let Ok(mut file) = File::open(path) {
            let mut magic = [0u8; 8];
            if file.read_exact(&mut magic).is_ok() {
                // ZIP: 50 4B 03 04
                if magic[0..4] == [0x50, 0x4B, 0x03, 0x04] {
                    return true;
                }
                // GZIP: 1F 8B
                if magic[0..2] == [0x1F, 0x8B] {
                    return true;
                }
                // BZIP2: 42 5A 68
                if magic[0..3] == [0x42, 0x5A, 0x68] {
                    return true;
                }
                // XZ: FD 37 7A 58 5A 00
                if magic[0..6] == [0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00] {
                    return true;
                }
                // 7Z: 37 7A BC AF 27 1C
                if magic[0..6] == [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C] {
                    return true;
                }
                // RAR: 52 61 72 21 1A 07
                if magic[0..6] == [0x52, 0x61, 0x72, 0x21, 0x1A, 0x07] {
                    return true;
                }
                // PNG: 89 50 4E 47
                if magic[0..4] == [0x89, 0x50, 0x4E, 0x47] {
                    return true;
                }
                // JPEG: FF D8 FF
                if magic[0..3] == [0xFF, 0xD8, 0xFF] {
                    return true;
                }
            }
        }

        false
    }
}

impl Default for Compressor {
    fn default() -> Self {
        Self::new(19)
    }
}
