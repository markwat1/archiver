use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use file_archiver::compressor::Compressor;
use file_archiver::deduplication::DeduplicationEngine;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use tempfile::TempDir;

/// テスト用のファイルを作成
fn create_test_file(dir: &TempDir, name: &str, size: usize) -> PathBuf {
    let path = dir.path().join(name);
    let mut file = File::create(&path).unwrap();
    
    // ランダムなデータを生成（圧縮可能なパターン）
    let pattern = b"Hello, World! This is a test file for benchmarking. ";
    let data: Vec<u8> = pattern
        .iter()
        .cycle()
        .take(size)
        .copied()
        .collect();
    
    file.write_all(&data).unwrap();
    path
}

/// 圧縮のベンチマーク
fn bench_compression(c: &mut Criterion) {
    let temp_dir = TempDir::new().unwrap();
    
    let sizes = vec![
        ("1KB", 1024),
        ("10KB", 10 * 1024),
        ("100KB", 100 * 1024),
        ("1MB", 1024 * 1024),
        ("10MB", 10 * 1024 * 1024),
    ];

    let mut group = c.benchmark_group("compression");
    
    for (name, size) in sizes {
        let file_path = create_test_file(&temp_dir, &format!("test_{}.txt", name), size);
        let compressor = Compressor::new(19);
        
        group.bench_with_input(BenchmarkId::from_parameter(name), &file_path, |b, path| {
            b.iter(|| {
                compressor.compress_file(black_box(path)).unwrap()
            });
        });
    }
    
    group.finish();
}

/// ハッシュ計算のベンチマーク
fn bench_hashing(c: &mut Criterion) {
    let temp_dir = TempDir::new().unwrap();
    
    let sizes = vec![
        ("1KB", 1024),
        ("10KB", 10 * 1024),
        ("100KB", 100 * 1024),
        ("1MB", 1024 * 1024),
        ("10MB", 10 * 1024 * 1024),
    ];

    let mut group = c.benchmark_group("hashing");
    
    for (name, size) in sizes {
        let file_path = create_test_file(&temp_dir, &format!("test_{}.txt", name), size);
        
        // メモリベースのハッシュ計算
        group.bench_with_input(
            BenchmarkId::new("memory", name),
            &file_path,
            |b, path| {
                b.iter(|| {
                    let data = fs::read(black_box(path)).unwrap();
                    DeduplicationEngine::calculate_digest(black_box(&data))
                });
            },
        );
        
        // ストリーミングハッシュ計算
        group.bench_with_input(
            BenchmarkId::new("streaming", name),
            &file_path,
            |b, path| {
                b.iter(|| {
                    DeduplicationEngine::calculate_digest_streaming(black_box(path)).unwrap()
                });
            },
        );
    }
    
    group.finish();
}

/// 重複排除のベンチマーク
fn bench_deduplication(c: &mut Criterion) {
    let mut group = c.benchmark_group("deduplication");
    
    // 異なるサイズのデータで重複排除をテスト
    let sizes = vec![
        ("1KB", 1024),
        ("10KB", 10 * 1024),
        ("100KB", 100 * 1024),
    ];
    
    for (name, size) in sizes {
        let data: Vec<u8> = (0..size).map(|i| (i % 256) as u8).collect();
        
        group.bench_with_input(BenchmarkId::from_parameter(name), &data, |b, d| {
            b.iter(|| {
                let mut engine = DeduplicationEngine::new();
                // 同じデータを複数回追加して重複排除をテスト
                for _ in 0..10 {
                    engine.add_content(black_box(d.clone()));
                }
            });
        });
    }
    
    group.finish();
}

/// 大きなファイルのストリーミング処理ベンチマーク
fn bench_large_file_streaming(c: &mut Criterion) {
    let temp_dir = TempDir::new().unwrap();
    
    // 100MBのファイルを作成
    let file_path = create_test_file(&temp_dir, "large_file.txt", 100 * 1024 * 1024);
    
    let mut group = c.benchmark_group("large_file");
    group.sample_size(10); // サンプル数を減らして時間を短縮
    
    // ストリーミング圧縮
    group.bench_function("streaming_compression", |b| {
        let compressor = Compressor::new(19);
        b.iter(|| {
            compressor.compress_file(black_box(&file_path)).unwrap()
        });
    });
    
    // ストリーミングハッシュ計算
    group.bench_function("streaming_hashing", |b| {
        b.iter(|| {
            DeduplicationEngine::calculate_digest_streaming(black_box(&file_path)).unwrap()
        });
    });
    
    group.finish();
}

criterion_group!(
    benches,
    bench_compression,
    bench_hashing,
    bench_deduplication,
    bench_large_file_streaming
);
criterion_main!(benches);
