//! アーカイバーコア
//!
//! このモジュールは、アーカイブ作成のコアロジックを提供します。
//! スキャン、圧縮、重複排除、アーカイブ書き込みを統合します。

use crate::archive_writer::ArchiveWriter;
use crate::compressor::Compressor;
use crate::deduplication::DeduplicationEngine;
use crate::error::AppError;
use crate::scanner::{EntryType, FileEntry, Scanner};
use crate::types::{ArchiveEntry, ArchiveStats};
use indicatif::{ProgressBar, ProgressStyle};
use rayon::prelude::*;
use std::path::Path;
use std::sync::Arc;

/// アーカイバーコア
///
/// ディレクトリをスキャンし、ファイルを圧縮・重複排除して
/// アーカイブファイルを作成します。
pub struct Archiver {
    /// 圧縮エンジン
    compressor: Compressor,
    /// 重複排除エンジン
    dedup_engine: DeduplicationEngine,
}

impl Archiver {
    /// 新しいアーカイバーを作成
    pub fn new(compression_level: i32) -> Self {
        Self {
            compressor: Compressor::new(compression_level),
            dedup_engine: DeduplicationEngine::new(),
        }
    }

    /// ディレクトリをアーカイブ
    ///
    /// 指定されたディレクトリを再帰的にスキャンし、すべてのファイルと
    /// ディレクトリをアーカイブファイルに保存します。
    ///
    /// # 処理フロー
    ///
    /// 1. ディレクトリをスキャン
    /// 2. ファイルを並列処理（圧縮とハッシュ計算）
    /// 3. 重複排除を実行
    /// 4. アーカイブファイルに書き込み
    /// 5. ディレクトリとシンボリックリンクを処理
    /// 6. アーカイブを完成
    ///
    /// # 引数
    ///
    /// * `source_dir` - アーカイブ対象のソースディレクトリ
    /// * `archive_path` - 出力するアーカイブファイルのパス
    /// * `verbose` - 詳細ログを表示するかどうか
    ///
    /// # 戻り値
    ///
    /// アーカイブ統計情報（ファイル数、圧縮率、重複排除効果など）
    ///
    /// # エラー
    ///
    /// - ディレクトリが存在しない場合
    /// - ファイルの読み込みに失敗した場合
    /// - アーカイブの書き込みに失敗した場合
    pub fn create_archive(
        &mut self,
        source_dir: &Path,
        archive_path: &Path,
        verbose: bool,
    ) -> Result<ArchiveStats, AppError> {
        // ステップ1: ディレクトリをスキャン
        if verbose {
            println!("ディレクトリをスキャンしています: {}", source_dir.display());
        }
        
        let entries = Scanner::scan_directory(source_dir)?;
        
        if verbose {
            println!("{}個のエントリを検出しました", entries.len());
        }

        // ファイルとディレクトリを分離
        let (files, non_files): (Vec<_>, Vec<_>) = entries
            .into_iter()
            .partition(|e| matches!(e.entry_type, EntryType::File));

        // プログレスバーを作成
        let progress = if verbose {
            let pb = ProgressBar::new((files.len() + non_files.len()) as u64);
            pb.set_style(
                ProgressStyle::default_bar()
                    .template("[{elapsed_precise}] {bar:40.cyan/blue} {pos}/{len} {msg}")
                    .unwrap()
                    .progress_chars("=>-"),
            );
            Some(Arc::new(pb))
        } else {
            None
        };

        // ステップ2: ファイルを並列処理して圧縮とハッシュ計算を実行
        // Rayonを使用して複数のCPUコアで並列処理を実行
        if verbose {
            println!("ファイルを並列処理しています...");
        }

        let compressor = Compressor::new(self.compressor.compression_level);
        let processed_files: Vec<_> = files
            .par_iter() // Rayonの並列イテレータを使用
            .filter_map(|entry| {
                // プログレスバーを更新
                if let Some(ref pb) = progress {
                    pb.set_message(format!("処理中: {}", entry.relative_path.display()));
                }

                // ファイルを圧縮してハッシュを計算
                let result = self.process_file_parallel(entry, &compressor);
                
                if let Some(ref pb) = progress {
                    pb.inc(1);
                }

                // エラーが発生した場合は警告を表示して続行
                match result {
                    Ok(data) => Some(data),
                    Err(e) => {
                        eprintln!(
                            "警告: ファイルの処理に失敗しました: {} - {}",
                            entry.path.display(),
                            e
                        );
                        None
                    }
                }
            })
            .collect();

        // ステップ3: アーカイブライターを作成
        let mut writer = ArchiveWriter::create(archive_path)?;

        // 統計情報を初期化
        let mut stats = ArchiveStats {
            files_processed: 0,
            directories_processed: 0,
            original_size: 0,
            compressed_size: 0,
            dedup_saved_size: 0,
        };

        // ステップ4: 処理済みファイルを重複排除してアーカイブに追加
        for (entry, compressed_data, original_digest, original_size, compressed_size) in processed_files {
            // 統計情報を更新
            stats.original_size += original_size;
            stats.compressed_size += compressed_size;

            // 重複排除を実行: SHA-256ハッシュで同一ファイルを検出
            let dedup_result = self.dedup_engine.add_content(compressed_data);

            // 重複している場合、節約されたサイズを計算
            // 同じ内容のファイルは一度だけ保存されるため、2回目以降は節約となる
            if dedup_result.is_duplicate {
                stats.dedup_saved_size += compressed_size;
            }

            // アーカイブエントリを作成
            let archive_entry = ArchiveEntry {
                relative_path: entry.relative_path.clone(),
                metadata: entry.metadata.clone(),
                entry_type: entry.entry_type.clone(),
                content_id: Some(dedup_result.content_id),
                digest: Some(original_digest),
            };

            // データを取得（重複していない場合のみ実際のデータを書き込む）
            // 重複ファイルの場合は、既存のコンテンツIDを参照するだけでデータは書き込まない
            let data = if !dedup_result.is_duplicate {
                self.dedup_engine.get_content(dedup_result.content_id)
            } else {
                None
            };

            writer.add_entry(archive_entry, data)?;
            stats.files_processed += 1;
        }

        // ステップ5: ディレクトリとシンボリックリンクを処理
        for entry in non_files {
            if let Some(ref pb) = progress {
                pb.set_message(format!("処理中: {}", entry.relative_path.display()));
            }

            match entry.entry_type {
                EntryType::Directory => {
                    self.process_directory(&entry, &mut writer)?;
                    stats.directories_processed += 1;
                }
                EntryType::Symlink { .. } => {
                    self.process_symlink(&entry, &mut writer)?;
                }
                _ => {}
            }

            if let Some(ref pb) = progress {
                pb.inc(1);
            }
        }

        if let Some(pb) = progress {
            pb.finish_with_message("完了");
        }

        // ステップ6: アーカイブを完成させる
        writer.finalize(stats.clone())?;

        if verbose {
            self.print_stats(&stats);
        }

        Ok(stats)
    }

    /// ファイルを並列処理用に処理（圧縮とハッシュ計算）
    ///
    /// ファイルを圧縮し、SHA-256ハッシュを計算します。
    /// 大きなファイル（100MB以上）はストリーミング処理を使用します。
    ///
    /// # 戻り値
    ///
    /// (エントリ, 圧縮データ, ダイジェスト, 元のサイズ, 圧縮後のサイズ)
    fn process_file_parallel(
        &self,
        entry: &FileEntry,
        compressor: &Compressor,
    ) -> Result<(FileEntry, Vec<u8>, [u8; 32], u64, u64), AppError> {
        const LARGE_FILE_THRESHOLD: u64 = 100 * 1024 * 1024; // 100MB

        // ファイルが空の場合
        if entry.metadata.size == 0 {
            return Ok((
                entry.clone(),
                Vec::new(),
                [0u8; 32],
                0,
                0,
            ));
        }

        // 大きなファイルはストリーミングでダイジェストを計算
        let original_digest = if entry.metadata.size >= LARGE_FILE_THRESHOLD {
            DeduplicationEngine::calculate_digest_streaming(&entry.path)?
        } else {
            // 小さなファイルは一度に読み込んでダイジェストを計算
            let original_data = std::fs::read(&entry.path)?;
            DeduplicationEngine::calculate_digest(&original_data)
        };

        // ファイルを圧縮
        let compression_result = compressor.compress_file(&entry.path)?;

        Ok((
            entry.clone(),
            compression_result.compressed_data,
            original_digest,
            compression_result.original_size,
            compression_result.compressed_size,
        ))
    }

    /// ディレクトリを処理
    fn process_directory(
        &self,
        entry: &FileEntry,
        writer: &mut ArchiveWriter,
    ) -> Result<(), AppError> {
        let archive_entry = ArchiveEntry {
            relative_path: entry.relative_path.clone(),
            metadata: entry.metadata.clone(),
            entry_type: entry.entry_type.clone(),
            content_id: None,
            digest: None,
        };

        writer.add_entry(archive_entry, None)?;
        Ok(())
    }

    /// シンボリックリンクを処理
    fn process_symlink(
        &self,
        entry: &FileEntry,
        writer: &mut ArchiveWriter,
    ) -> Result<(), AppError> {
        let archive_entry = ArchiveEntry {
            relative_path: entry.relative_path.clone(),
            metadata: entry.metadata.clone(),
            entry_type: entry.entry_type.clone(),
            content_id: None,
            digest: None,
        };

        writer.add_entry(archive_entry, None)?;
        Ok(())
    }

    /// 統計情報を表示
    fn print_stats(&self, stats: &ArchiveStats) {
        println!("\n=== アーカイブ作成完了 ===");
        println!("処理したファイル数: {}", stats.files_processed);
        println!("処理したディレクトリ数: {}", stats.directories_processed);
        println!(
            "元のサイズ: {:.2} MB",
            stats.original_size as f64 / 1_048_576.0
        );
        println!(
            "圧縮後のサイズ: {:.2} MB",
            stats.compressed_size as f64 / 1_048_576.0
        );
        println!("圧縮率: {:.2}%", stats.compression_ratio());
        println!(
            "重複排除により節約: {:.2} MB ({:.2}%)",
            stats.dedup_saved_size as f64 / 1_048_576.0,
            stats.dedup_ratio()
        );
    }
}

impl Default for Archiver {
    fn default() -> Self {
        Self::new(19)
    }
}
