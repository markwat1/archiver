use file_archiver::archiver::Archiver;
use file_archiver::extractor::Extractor;
use std::fs;
use tempfile::TempDir;

#[test]
fn test_archiver_basic() {
    // テスト用の一時ディレクトリを作成
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // テストファイルを作成
    let test_file = source_dir.join("test.txt");
    fs::write(&test_file, b"Hello, World!").unwrap();

    // サブディレクトリとファイルを作成
    let sub_dir = source_dir.join("subdir");
    fs::create_dir(&sub_dir).unwrap();
    let sub_file = sub_dir.join("sub_test.txt");
    fs::write(&sub_file, b"Nested file").unwrap();

    // アーカイブファイルのパス
    let archive_path = temp_dir.path().join("test.archive");

    // アーカイバーを作成してアーカイブを実行
    let mut archiver = Archiver::new(19);
    let result = archiver.create_archive(&source_dir, &archive_path, false);

    // 結果を検証
    if let Err(e) = &result {
        eprintln!("Error creating archive: {:?}", e);
    }
    assert!(result.is_ok());
    let stats = result.unwrap();
    
    // ファイルとディレクトリが処理されたことを確認
    assert!(stats.files_processed >= 2);
    assert!(stats.directories_processed >= 2); // source_dir と subdir
    assert!(stats.original_size > 0);
}

#[test]
fn test_archiver_deduplication() {
    // テスト用の一時ディレクトリを作成
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // 同じ内容のファイルを複数作成（重複排除のテスト）
    let content = b"Duplicate content for testing";
    fs::write(source_dir.join("file1.txt"), content).unwrap();
    fs::write(source_dir.join("file2.txt"), content).unwrap();
    fs::write(source_dir.join("file3.txt"), content).unwrap();

    // アーカイブファイルのパス
    let archive_path = temp_dir.path().join("dedup_test.archive");

    // アーカイバーを作成してアーカイブを実行
    let mut archiver = Archiver::new(19);
    let result = archiver.create_archive(&source_dir, &archive_path, false);

    // 結果を検証
    assert!(result.is_ok());
    let stats = result.unwrap();
    
    // 重複排除が機能していることを確認
    assert_eq!(stats.files_processed, 3);
    assert!(stats.dedup_saved_size > 0, "重複排除により節約されたサイズがあるはず");
}

#[test]
fn test_archiver_with_verbose() {
    // テスト用の一時ディレクトリを作成
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // テストファイルを作成
    fs::write(source_dir.join("test.txt"), b"Test content").unwrap();

    // アーカイブファイルのパス
    let archive_path = temp_dir.path().join("verbose_test.archive");

    // アーカイバーを作成してアーカイブを実行（verbose mode）
    let mut archiver = Archiver::new(19);
    let result = archiver.create_archive(&source_dir, &archive_path, true);

    // 結果を検証
    assert!(result.is_ok());
}

#[test]
fn test_end_to_end_archive_and_extract() {
    // テスト用の一時ディレクトリを作成
    let temp_dir = TempDir::new().unwrap();
    let source_dir = temp_dir.path().join("source");
    fs::create_dir(&source_dir).unwrap();

    // テストファイルを作成
    let test_content = b"Hello, World! This is a test file.";
    fs::write(source_dir.join("test.txt"), test_content).unwrap();

    // サブディレクトリとファイルを作成
    let sub_dir = source_dir.join("subdir");
    fs::create_dir(&sub_dir).unwrap();
    let sub_content = b"Nested file content";
    fs::write(sub_dir.join("nested.txt"), sub_content).unwrap();

    // 重複ファイルを作成
    fs::write(source_dir.join("duplicate1.txt"), test_content).unwrap();
    fs::write(source_dir.join("duplicate2.txt"), test_content).unwrap();

    // アーカイブファイルのパス
    let archive_path = temp_dir.path().join("test.archive");

    // アーカイブを作成
    let mut archiver = Archiver::new(19);
    let archive_result = archiver.create_archive(&source_dir, &archive_path, false);
    assert!(archive_result.is_ok(), "アーカイブ作成に失敗しました");
    
    let archive_stats = archive_result.unwrap();
    assert_eq!(archive_stats.files_processed, 4, "4つのファイルが処理されるべき");
    assert!(archive_stats.dedup_saved_size > 0, "重複排除により節約されたサイズがあるはず");

    // 展開先ディレクトリを作成
    let extract_dir = temp_dir.path().join("extracted");

    // アーカイブを展開
    let extractor = Extractor::new();
    let extract_result = extractor.extract(&archive_path, &extract_dir);
    if let Err(e) = &extract_result {
        eprintln!("Extract error: {:?}", e);
    }
    assert!(extract_result.is_ok(), "アーカイブ展開に失敗しました");
    
    let extract_stats = extract_result.unwrap();
    assert_eq!(extract_stats.files_extracted, 4, "4つのファイルが展開されるべき");
    assert!(extract_stats.directories_created >= 1, "少なくとも1つのディレクトリが作成されるべき");

    // ファイルの内容を検証
    let extracted_test = fs::read(extract_dir.join("test.txt")).unwrap();
    assert_eq!(&extracted_test, test_content, "test.txtの内容が一致しません");

    let extracted_nested = fs::read(extract_dir.join("subdir").join("nested.txt")).unwrap();
    assert_eq!(&extracted_nested, sub_content, "nested.txtの内容が一致しません");

    let extracted_dup1 = fs::read(extract_dir.join("duplicate1.txt")).unwrap();
    assert_eq!(&extracted_dup1, test_content, "duplicate1.txtの内容が一致しません");

    let extracted_dup2 = fs::read(extract_dir.join("duplicate2.txt")).unwrap();
    assert_eq!(&extracted_dup2, test_content, "duplicate2.txtの内容が一致しません");

    // ディレクトリ構造を検証
    assert!(extract_dir.join("subdir").is_dir(), "subdirディレクトリが存在するべき");
}
