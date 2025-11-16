use file_archiver::archiver::Archiver;
use file_archiver::extractor::Extractor;
use std::fs::{self, File};
use std::io::Write;
use std::time::Instant;
use tempfile::TempDir;

/// パフォーマンステスト: 多数のファイルを並列処理
#[test]
fn test_parallel_processing_performance() {
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // 100個のファイルを作成（各10KB）
    let file_count = 100;
    let file_size = 10 * 1024; // 10KB
    
    println!("{}個のテストファイルを作成中...", file_count);
    for i in 0..file_count {
        let file_path = source_dir.join(format!("file_{:03}.txt", i));
        let mut file = File::create(&file_path).unwrap();
        
        // 各ファイルに異なるデータを書き込む（圧縮可能なパターン）
        let pattern = format!("File {} content: ", i).repeat(file_size / 20);
        file.write_all(pattern.as_bytes()).unwrap();
    }

    let archive_path = temp_dir.path().join("test.archive");

    // アーカイブ作成のパフォーマンスを測定
    println!("アーカイブを作成中...");
    let start = Instant::now();
    let mut archiver = Archiver::new(19);
    let result = archiver.create_archive(&source_dir, &archive_path, false);
    let duration = start.elapsed();

    assert!(result.is_ok(), "アーカイブ作成に失敗しました");
    let stats = result.unwrap();

    println!("アーカイブ作成完了: {:.2}秒", duration.as_secs_f64());
    println!("処理したファイル数: {}", stats.files_processed);
    println!("元のサイズ: {:.2} MB", stats.original_size as f64 / 1_048_576.0);
    println!("圧縮後のサイズ: {:.2} MB", stats.compressed_size as f64 / 1_048_576.0);
    println!("圧縮率: {:.2}%", stats.compression_ratio());

    assert_eq!(stats.files_processed, file_count);
    
    // 並列処理により、合理的な時間内に完了することを確認
    // 100ファイルを30秒以内に処理できるはず
    assert!(duration.as_secs() < 30, "処理時間が長すぎます: {:?}", duration);
}

/// パフォーマンステスト: 大きなファイルのストリーミング処理
#[test]
fn test_large_file_streaming() {
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // 50MBのファイルを作成（ストリーミング処理のテスト）
    let file_path = source_dir.join("large_file.txt");
    let mut file = File::create(&file_path).unwrap();
    
    println!("大きなファイルを作成中...");
    let chunk_size = 1024 * 1024; // 1MB
    let chunk = vec![b'A'; chunk_size];
    for _ in 0..50 {
        file.write_all(&chunk).unwrap();
    }
    drop(file);

    let archive_path = temp_dir.path().join("large.archive");

    // アーカイブ作成
    println!("大きなファイルをアーカイブ中...");
    let start = Instant::now();
    let mut archiver = Archiver::new(19);
    let result = archiver.create_archive(&source_dir, &archive_path, false);
    let duration = start.elapsed();

    assert!(result.is_ok(), "アーカイブ作成に失敗しました");
    let stats = result.unwrap();

    println!("アーカイブ作成完了: {:.2}秒", duration.as_secs_f64());
    println!("元のサイズ: {:.2} MB", stats.original_size as f64 / 1_048_576.0);
    println!("圧縮後のサイズ: {:.2} MB", stats.compressed_size as f64 / 1_048_576.0);
    println!("圧縮率: {:.2}%", stats.compression_ratio());

    // ストリーミング処理により、メモリ効率的に処理されることを確認
    // 50MBのファイルを60秒以内に処理できるはず
    assert!(duration.as_secs() < 60, "処理時間が長すぎます: {:?}", duration);

    // 展開もテスト
    let extract_dir = temp_dir.path().join("extracted");
    println!("アーカイブを展開中...");
    let start = Instant::now();
    let extractor = Extractor::new();
    let result = extractor.extract(&archive_path, &extract_dir);
    let duration = start.elapsed();

    assert!(result.is_ok(), "アーカイブ展開に失敗しました");
    println!("展開完了: {:.2}秒", duration.as_secs_f64());

    // ファイルが正しく復元されたことを確認
    let extracted_file = extract_dir.join("large_file.txt");
    assert!(extracted_file.exists());
    let metadata = fs::metadata(&extracted_file).unwrap();
    assert_eq!(metadata.len(), 50 * 1024 * 1024);
}

/// パフォーマンステスト: 重複ファイルの処理
#[test]
fn test_deduplication_performance() {
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // 同じ内容のファイルを50個作成
    let content = b"This is duplicate content that will be deduplicated.".repeat(100);
    
    println!("重複ファイルを作成中...");
    for i in 0..50 {
        let file_path = source_dir.join(format!("duplicate_{:02}.txt", i));
        fs::write(&file_path, &content).unwrap();
    }

    let archive_path = temp_dir.path().join("dedup.archive");

    // アーカイブ作成
    println!("重複排除を実行中...");
    let start = Instant::now();
    let mut archiver = Archiver::new(19);
    let result = archiver.create_archive(&source_dir, &archive_path, false);
    let duration = start.elapsed();

    assert!(result.is_ok(), "アーカイブ作成に失敗しました");
    let stats = result.unwrap();

    println!("重複排除完了: {:.2}秒", duration.as_secs_f64());
    println!("処理したファイル数: {}", stats.files_processed);
    println!("元のサイズ: {:.2} KB", stats.original_size as f64 / 1024.0);
    println!("圧縮後のサイズ: {:.2} KB", stats.compressed_size as f64 / 1024.0);
    println!("重複排除により節約: {:.2} KB ({:.2}%)", 
             stats.dedup_saved_size as f64 / 1024.0,
             stats.dedup_ratio());

    assert_eq!(stats.files_processed, 50);
    
    // 重複排除により節約されたサイズがあることを確認
    assert!(stats.dedup_saved_size > 0, "重複排除により節約されたサイズがあるはず");
    
    // アーカイブファイルのサイズを確認
    let archive_size = fs::metadata(&archive_path).unwrap().len();
    println!("アーカイブファイルサイズ: {:.2} KB", archive_size as f64 / 1024.0);
    
    // 重複排除により、アーカイブサイズが元のサイズよりも大幅に小さくなるはず
    // 50個の同じファイルなので、アーカイブサイズは元のサイズの5%以下になるはず
    assert!(archive_size < stats.original_size / 20, 
            "アーカイブサイズが大きすぎます: {} > {}", 
            archive_size, stats.original_size / 20);
}
