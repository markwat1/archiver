//! # ファイルアーカイバー
//!
//! 高性能な圧縮と重複排除機能を備えたファイルアーカイブライブラリ
//!
//! ## 概要
//!
//! このライブラリは、ディレクトリ構造とファイル属性を完全に保存し、
//! Zstandard圧縮とSHA-256ハッシュによる重複排除を提供します。
//!
//! ## 主な機能
//!
//! - **高圧縮率**: Zstandard（zstd）アルゴリズムによる高い圧縮率
//! - **重複排除**: SHA-256ハッシュによる自動重複検出
//! - **属性保存**: パーミッション、タイムスタンプ、所有者情報の完全な保存
//! - **並列処理**: Rayonによる高速な並列圧縮とハッシュ計算
//! - **セキュリティ**: パストラバーサル攻撃やシンボリックリンク攻撃からの保護
//!
//! ## 使用例
//!
//! ```no_run
//! use file_archiver::archiver::Archiver;
//! use std::path::Path;
//!
//! // アーカイブを作成
//! let mut archiver = Archiver::new(19); // 圧縮レベル19
//! let stats = archiver.create_archive(
//!     Path::new("source_dir"),
//!     Path::new("archive.rarch"),
//!     false // verbose
//! ).expect("アーカイブ作成に失敗");
//!
//! println!("圧縮率: {:.2}%", stats.compression_ratio());
//! ```
//!
//! ## モジュール構成
//!
//! - [`error`]: エラー型の定義
//! - [`types`]: 共通型とデータ構造
//! - [`scanner`]: ファイルシステムのスキャン
//! - [`compressor`]: ファイルの圧縮と解凍
//! - [`deduplication`]: 重複排除エンジン
//! - [`archive_writer`]: アーカイブファイルの書き込み
//! - [`archive_reader`]: アーカイブファイルの読み込み
//! - [`extractor`]: アーカイブの展開
//! - [`archiver`]: アーカイブ作成のコアロジック
//! - [`cli`]: コマンドラインインターフェース
//! - [`security`]: セキュリティ機能

pub mod error;
pub mod types;
pub mod scanner;
pub mod compressor;
pub mod deduplication;
pub mod archive_writer;
pub mod archive_reader;
pub mod extractor;
pub mod archiver;
pub mod cli;
pub mod security;
