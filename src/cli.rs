use crate::archiver::Archiver;
use crate::error::AppError;
use crate::extractor::Extractor;
use crate::security::SecurityConfig;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::time::Instant;

/// ファイルアーカイバー - 高性能な圧縮と重複排除機能を備えたアーカイブツール
#[derive(Parser, Debug)]
#[command(name = "file-archiver")]
#[command(author = "File Archiver Team")]
#[command(version = "0.1.0")]
#[command(about = "ファイルアーカイバー - 高性能な圧縮と重複排除機能を備えたアーカイブツール", long_about = None)]
pub struct CliArgs {
    /// コマンド
    #[command(subcommand)]
    pub command: Command,

    /// 詳細ログ出力を有効にする
    #[arg(short, long, global = true)]
    pub verbose: bool,
}

/// コマンド
#[derive(Subcommand, Debug)]
pub enum Command {
    /// アーカイブを作成する
    #[command(name = "create", alias = "c")]
    Create {
        /// アーカイブ対象のソースディレクトリ
        #[arg(value_name = "SOURCE_DIR")]
        source_dir: PathBuf,

        /// 出力するアーカイブファイルのパス
        #[arg(value_name = "ARCHIVE_FILE")]
        archive_path: PathBuf,

        /// 圧縮レベル (1-22, デフォルト: 19)
        #[arg(short = 'l', long, default_value = "19")]
        compression_level: i32,
    },

    /// アーカイブの内容を表示する
    #[command(name = "list", alias = "l")]
    List {
        /// 表示するアーカイブファイルのパス
        #[arg(value_name = "ARCHIVE_FILE")]
        archive_path: PathBuf,

        /// 詳細情報を表示する
        #[arg(short = 'd', long)]
        detailed: bool,
    },

    /// アーカイブを展開する
    #[command(name = "extract", alias = "x")]
    Extract {
        /// 展開するアーカイブファイルのパス
        #[arg(value_name = "ARCHIVE_FILE")]
        archive_path: PathBuf,

        /// 展開先のディレクトリ
        #[arg(value_name = "DEST_DIR")]
        dest_dir: PathBuf,

        /// アーカイブファイルの最大サイズ（バイト）
        #[arg(long)]
        max_archive_size: Option<u64>,

        /// エントリの最大数
        #[arg(long)]
        max_entry_count: Option<u64>,

        /// 個別ファイルの最大サイズ（バイト）
        #[arg(long)]
        max_file_size: Option<u64>,

        /// パスの最大長（文字数）
        #[arg(long)]
        max_path_length: Option<usize>,
    },
}

/// コマンドライン引数を解析
pub fn parse_args() -> CliArgs {
    CliArgs::parse()
}

/// CLIを実行
pub fn run(args: CliArgs) -> Result<(), AppError> {
    let start_time = Instant::now();

    match args.command {
        Command::Create {
            source_dir,
            archive_path,
            compression_level,
        } => {
            // 入力検証
            if !source_dir.exists() {
                eprintln!("エラー: ソースディレクトリが存在しません: {}", source_dir.display());
                return Err(crate::error::ScanError::DirectoryNotFound(source_dir).into());
            }

            if !source_dir.is_dir() {
                eprintln!("エラー: 指定されたパスはディレクトリではありません: {}", source_dir.display());
                return Err(crate::error::ScanError::DirectoryNotFound(source_dir).into());
            }

            // 圧縮レベルの検証
            if !(1..=22).contains(&compression_level) {
                eprintln!("エラー: 圧縮レベルは1から22の範囲で指定してください");
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "無効な圧縮レベル",
                )
                .into());
            }

            // アーカイブファイルが既に存在する場合の確認
            if archive_path.exists() {
                print!("警告: アーカイブファイルが既に存在します。上書きしますか? (y/N): ");
                use std::io::{self, Write};
                io::stdout().flush().unwrap();

                let mut input = String::new();
                io::stdin().read_line(&mut input).unwrap();
                let input = input.trim().to_lowercase();

                if input != "y" && input != "yes" {
                    println!("処理を中止しました。");
                    return Ok(());
                }
            }

            println!("=== アーカイブ作成を開始します ===");
            println!("ソースディレクトリ: {}", source_dir.display());
            println!("アーカイブファイル: {}", archive_path.display());
            println!("圧縮レベル: {}", compression_level);
            println!();

            // アーカイバーを作成して実行
            let mut archiver = Archiver::new(compression_level);
            let stats = archiver.create_archive(&source_dir, &archive_path, args.verbose)?;

            // 処理時間を計算
            let elapsed = start_time.elapsed();

            // サマリーを表示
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
            println!("処理時間: {:.2}秒", elapsed.as_secs_f64());
        }

        Command::List {
            archive_path,
            detailed,
        } => {
            // 入力検証
            if !archive_path.exists() {
                eprintln!("エラー: アーカイブファイルが存在しません: {}", archive_path.display());
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "アーカイブファイルが見つかりません",
                )
                .into());
            }

            if !archive_path.is_file() {
                eprintln!("エラー: 指定されたパスはファイルではありません: {}", archive_path.display());
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "無効なアーカイブファイル",
                )
                .into());
            }

            println!("=== アーカイブ内容 ===");
            println!("アーカイブファイル: {}", archive_path.display());
            println!();

            // アーカイブリーダーを開く
            let mut reader = crate::archive_reader::ArchiveReader::open(&archive_path)?;

            // 整合性を検証
            if args.verbose {
                println!("アーカイブの整合性を検証しています...");
                reader.verify_integrity()?;
                println!("✓ 整合性検証に成功しました");
                println!();
            }

            // ヘッダー情報を表示
            let header = reader.header();
            println!("バージョン: {}", header.version);
            println!("作成日時: {:?}", header.created_at);
            println!("エントリ数: {}", header.entry_count);
            println!();

            // エントリを取得
            let entries = reader.get_entries();

            // 統計情報を計算
            let mut file_count = 0;
            let mut dir_count = 0;
            let mut symlink_count = 0;
            let mut total_size = 0u64;

            for entry in entries {
                match &entry.entry_type {
                    crate::scanner::EntryType::File => {
                        file_count += 1;
                        total_size += entry.metadata.size;
                    }
                    crate::scanner::EntryType::Directory => {
                        dir_count += 1;
                    }
                    crate::scanner::EntryType::Symlink { .. } => {
                        symlink_count += 1;
                    }
                }
            }

            println!("=== 統計情報 ===");
            println!("ファイル数: {}", file_count);
            println!("ディレクトリ数: {}", dir_count);
            println!("シンボリックリンク数: {}", symlink_count);
            println!("合計サイズ: {:.2} MB", total_size as f64 / 1_048_576.0);
            println!();

            // エントリ一覧を表示
            println!("=== エントリ一覧 ===");
            
            if detailed {
                // 詳細表示
                for entry in entries {
                    let type_str = match &entry.entry_type {
                        crate::scanner::EntryType::File => "ファイル",
                        crate::scanner::EntryType::Directory => "ディレクトリ",
                        crate::scanner::EntryType::Symlink { .. } => "シンボリックリンク",
                    };

                    println!("パス: {}", entry.relative_path.display());
                    println!("  種類: {}", type_str);
                    
                    if matches!(entry.entry_type, crate::scanner::EntryType::File) {
                        println!("  サイズ: {} バイト ({:.2} KB)", 
                            entry.metadata.size,
                            entry.metadata.size as f64 / 1024.0
                        );
                    }
                    
                    println!("  パーミッション: {:o}", entry.metadata.permissions);
                    println!("  更新日時: {:?}", entry.metadata.modified_time);
                    
                    if let Some(content_id) = entry.content_id {
                        println!("  コンテンツID: {}", content_id);
                    }
                    
                    if let crate::scanner::EntryType::Symlink { target } = &entry.entry_type {
                        println!("  リンク先: {}", target.display());
                    }
                    
                    println!();
                }
            } else {
                // 簡易表示
                for entry in entries {
                    let type_char = match &entry.entry_type {
                        crate::scanner::EntryType::File => "F",
                        crate::scanner::EntryType::Directory => "D",
                        crate::scanner::EntryType::Symlink { .. } => "L",
                    };

                    if matches!(entry.entry_type, crate::scanner::EntryType::File) {
                        println!("[{}] {:>10} バイト  {}", 
                            type_char,
                            entry.metadata.size,
                            entry.relative_path.display()
                        );
                    } else {
                        println!("[{}] {:>10}        {}", 
                            type_char,
                            "",
                            entry.relative_path.display()
                        );
                    }
                }
            }

            println!();
            println!("合計: {} エントリ", entries.len());
        }

        Command::Extract {
            archive_path,
            dest_dir,
            max_archive_size,
            max_entry_count,
            max_file_size,
            max_path_length,
        } => {
            // 入力検証
            if !archive_path.exists() {
                eprintln!("エラー: アーカイブファイルが存在しません: {}", archive_path.display());
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "アーカイブファイルが見つかりません",
                )
                .into());
            }

            if !archive_path.is_file() {
                eprintln!("エラー: 指定されたパスはファイルではありません: {}", archive_path.display());
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "無効なアーカイブファイル",
                )
                .into());
            }

            println!("=== アーカイブ展開を開始します ===");
            println!("アーカイブファイル: {}", archive_path.display());
            println!("展開先ディレクトリ: {}", dest_dir.display());

            // セキュリティ設定を構築
            let security_config = if max_archive_size.is_some()
                || max_entry_count.is_some()
                || max_file_size.is_some()
                || max_path_length.is_some()
            {
                let default_config = SecurityConfig::default();
                SecurityConfig::custom(
                    max_archive_size.unwrap_or(default_config.max_archive_size),
                    max_entry_count.unwrap_or(default_config.max_entry_count),
                    max_file_size.unwrap_or(default_config.max_file_size),
                    max_path_length.unwrap_or(default_config.max_path_length),
                )
            } else {
                SecurityConfig::default()
            };

            if args.verbose {
                println!("セキュリティ設定:");
                println!("  最大アーカイブサイズ: {} バイト", security_config.max_archive_size);
                println!("  最大エントリ数: {}", security_config.max_entry_count);
                println!("  最大ファイルサイズ: {} バイト", security_config.max_file_size);
                println!("  最大パス長: {} 文字", security_config.max_path_length);
            }
            println!();

            if args.verbose {
                println!("アーカイブの整合性を検証しています...");
            }

            // 展開エンジンを作成して実行
            let extractor = Extractor::with_security_config(security_config);
            let stats = extractor.extract(&archive_path, &dest_dir)?;

            // 処理時間を計算
            let elapsed = start_time.elapsed();

            // サマリーを表示
            println!("\n=== アーカイブ展開完了 ===");
            println!("展開したファイル数: {}", stats.files_extracted);
            println!("作成したディレクトリ数: {}", stats.directories_created);
            println!(
                "展開した合計サイズ: {:.2} MB",
                stats.total_size as f64 / 1_048_576.0
            );
            println!("処理時間: {:.2}秒", elapsed.as_secs_f64());
        }
    }

    Ok(())
}
