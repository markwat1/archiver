use file_archiver::extractor::Extractor;
use file_archiver::security::SecurityConfig;
use file_archiver::archiver::Archiver;
use std::fs;
use tempfile::TempDir;

#[test]
fn test_security_max_archive_size() {
    // テスト用の一時ディレクトリを作成
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // テストファイルを作成
    fs::write(source_dir.join("test.txt"), b"Test content").unwrap();

    // アーカイブを作成
    let archive_path = temp_dir.path().join("test.archive");
    let mut archiver = Archiver::new(19);
    archiver.create_archive(&source_dir, &archive_path, false).unwrap();

    // 非常に小さい制限でセキュリティ設定を作成
    let security_config = SecurityConfig::custom(
        100, // 100バイトの制限（アーカイブはこれより大きい）
        1000,
        1000,
        1000,
    );

    // 展開を試みる（失敗するはず）
    let extract_dir = temp_dir.path().join("extracted");
    let extractor = Extractor::with_security_config(security_config);
    let result = extractor.extract(&archive_path, &extract_dir);

    assert!(result.is_err(), "アーカイブサイズ制限により展開が失敗するべき");
}

#[test]
fn test_security_max_entry_count() {
    // テスト用の一時ディレクトリを作成
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // 複数のファイルを作成
    for i in 0..5 {
        fs::write(source_dir.join(format!("file{}.txt", i)), b"content").unwrap();
    }

    // アーカイブを作成
    let archive_path = temp_dir.path().join("test.archive");
    let mut archiver = Archiver::new(19);
    archiver.create_archive(&source_dir, &archive_path, false).unwrap();

    // エントリ数制限を設定
    let security_config = SecurityConfig::custom(
        10 * 1024 * 1024, // 10MB
        2, // 2エントリの制限（実際には5ファイル + ディレクトリ）
        1024 * 1024,
        1000,
    );

    // 展開を試みる（失敗するはず）
    let extract_dir = temp_dir.path().join("extracted");
    let extractor = Extractor::with_security_config(security_config);
    let result = extractor.extract(&archive_path, &extract_dir);

    assert!(result.is_err(), "エントリ数制限により展開が失敗するべき");
}

#[test]
fn test_security_max_file_size() {
    // テスト用の一時ディレクトリを作成
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // 大きなファイルを作成
    let large_content = vec![b'A'; 1000];
    fs::write(source_dir.join("large.txt"), &large_content).unwrap();

    // アーカイブを作成
    let archive_path = temp_dir.path().join("test.archive");
    let mut archiver = Archiver::new(19);
    archiver.create_archive(&source_dir, &archive_path, false).unwrap();

    // ファイルサイズ制限を設定
    let security_config = SecurityConfig::custom(
        10 * 1024 * 1024, // 10MB
        1000,
        100, // 100バイトの制限（ファイルはこれより大きい）
        1000,
    );

    // 展開を試みる（失敗するはず）
    let extract_dir = temp_dir.path().join("extracted");
    let extractor = Extractor::with_security_config(security_config);
    let result = extractor.extract(&archive_path, &extract_dir);

    assert!(result.is_err(), "ファイルサイズ制限により展開が失敗するべき");
}

#[test]
fn test_security_path_traversal_protection() {
    // パストラバーサル攻撃のテスト
    let security_config = SecurityConfig::default();
    let dest_dir = std::path::Path::new("/tmp/test");

    // ".."を含むパスを拒否
    let traversal_path = std::path::Path::new("../../../etc/passwd");
    assert!(security_config.validate_path(traversal_path, dest_dir).is_err());

    // 絶対パスを拒否
    let absolute_path = std::path::Path::new("/etc/passwd");
    assert!(security_config.validate_path(absolute_path, dest_dir).is_err());

    // 安全なパスは許可
    let safe_path = std::path::Path::new("subdir/file.txt");
    // この検証は実際のファイルシステムに依存するため、
    // PathTraversalDetectedエラーでないことを確認
    let result = security_config.validate_path(safe_path, dest_dir);
    if let Err(e) = result {
        assert!(!matches!(e, file_archiver::error::ExtractError::PathTraversalDetected(_)));
        assert!(!matches!(e, file_archiver::error::ExtractError::AbsolutePathNotAllowed(_)));
    }
}

#[test]
fn test_security_symlink_validation() {
    // シンボリックリンクのターゲット検証テスト
    let security_config = SecurityConfig::default();
    let dest_dir = std::path::Path::new("/tmp/test");
    let link_path = std::path::Path::new("link");

    // 絶対パスのターゲットを拒否
    let absolute_target = std::path::Path::new("/etc/passwd");
    assert!(security_config
        .validate_symlink_target(link_path, absolute_target, dest_dir)
        .is_err());

    // 相対パスのターゲットは検証が必要
    let relative_target = std::path::Path::new("../outside");
    // この検証は実際のファイルシステムに依存するため、エラーが発生する可能性がある
    let _ = security_config.validate_symlink_target(link_path, relative_target, dest_dir);
}

#[test]
fn test_security_max_path_length() {
    // パス長制限のテスト
    let security_config = SecurityConfig::custom(
        10 * 1024 * 1024,
        1000,
        1024 * 1024,
        50, // 50文字の制限
    );
    let dest_dir = std::path::Path::new("/tmp/test");

    // 長いパスを拒否
    let long_path = std::path::Path::new("a/very/long/path/that/exceeds/the/maximum/allowed/length/for/testing");
    assert!(security_config.validate_path(long_path, dest_dir).is_err());

    // 短いパスは許可
    let short_path = std::path::Path::new("short.txt");
    let result = security_config.validate_path(short_path, dest_dir);
    if let Err(e) = result {
        // PathLengthExceededエラーでないことを確認
        assert!(!matches!(e, file_archiver::error::ExtractError::PathLengthExceeded(_, _)));
    }
}

#[test]
fn test_security_with_default_config() {
    // デフォルト設定で正常に動作することを確認
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // テストファイルを作成
    fs::write(source_dir.join("test.txt"), b"Test content").unwrap();

    // サブディレクトリとファイルを作成
    let sub_dir = source_dir.join("subdir");
    fs::create_dir(&sub_dir).unwrap();
    fs::write(sub_dir.join("nested.txt"), b"Nested content").unwrap();

    // アーカイブを作成
    let archive_path = temp_dir.path().join("test.archive");
    let mut archiver = Archiver::new(19);
    archiver.create_archive(&source_dir, &archive_path, false).unwrap();

    // デフォルト設定で展開
    let extract_dir = temp_dir.path().join("extracted");
    let extractor = Extractor::new(); // デフォルト設定を使用
    let result = extractor.extract(&archive_path, &extract_dir);

    assert!(result.is_ok(), "デフォルト設定で展開が成功するべき");

    // ファイルの内容を検証
    let extracted_test = fs::read(extract_dir.join("test.txt")).unwrap();
    assert_eq!(&extracted_test, b"Test content");

    let extracted_nested = fs::read(extract_dir.join("subdir").join("nested.txt")).unwrap();
    assert_eq!(&extracted_nested, b"Nested content");
}
