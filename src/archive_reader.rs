//! アーカイブリーダー
//!
//! このモジュールは、カスタムバイナリ形式（.rarch）の
//! アーカイブファイルを読み込む機能を提供します。

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::error::IntegrityError;
use crate::types::{ArchiveEntry, ArchiveHeader, ContentId};

/// アーカイブリーダー
///
/// アーカイブファイルを読み込み、エントリ情報とコンテンツを取得します。
/// 整合性検証機能も提供します。
pub struct ArchiveReader {
    file: BufReader<File>,
    header: ArchiveHeader,
    entries: Vec<ArchiveEntry>,
    content_map: HashMap<ContentId, u64>,
}

impl ArchiveReader {
    /// アーカイブファイルを開く
    ///
    /// アーカイブファイルを開き、ヘッダーとメタデータを読み込みます。
    /// マジックナンバーとバージョンの検証も行います。
    ///
    /// # 引数
    ///
    /// * `path` - 開くアーカイブファイルのパス
    ///
    /// # 戻り値
    ///
    /// 新しいアーカイブリーダーインスタンス
    ///
    /// # エラー
    ///
    /// - ファイルが存在しない場合
    /// - ヘッダーの読み込みに失敗した場合
    /// - マジックナンバーが不正な場合
    /// - サポートされていないバージョンの場合
    pub fn open(path: &Path) -> Result<Self, std::io::Error> {
        let file = File::open(path)?;
        let mut reader = BufReader::new(file);

        // ヘッダーを読み込む
        let header = Self::read_header(&mut reader)?;

        // マジックナンバーを検証
        if !header.verify_magic() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                IntegrityError::InvalidMagicNumber,
            ));
        }

        // バージョンを検証
        if header.version != 1 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                IntegrityError::UnsupportedVersion(header.version),
            ));
        }

        // コンテンツマップを構築（ContentId -> ファイル内オフセット）
        let content_map = Self::build_content_map(&mut reader, &header)?;

        // メタデータセクションに移動
        reader.seek(SeekFrom::Start(header.metadata_offset))?;

        // エントリ情報を読み込む
        let entries = Self::read_entries(&mut reader, header.entry_count)?;

        Ok(Self {
            file: reader,
            header,
            entries,
            content_map,
        })
    }

    /// ヘッダーを読み込む
    fn read_header(reader: &mut BufReader<File>) -> Result<ArchiveHeader, std::io::Error> {
        // bincodeを使用してヘッダーをデシリアライズ
        bincode::deserialize_from(reader).map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("ヘッダーの読み込みに失敗しました: {}", e),
            )
        })
    }

    /// コンテンツマップを構築
    fn build_content_map(
        reader: &mut BufReader<File>,
        header: &ArchiveHeader,
    ) -> Result<HashMap<ContentId, u64>, std::io::Error> {
        let mut content_map = HashMap::new();
        
        // ヘッダープレースホルダーの後からコンテンツセクションが始まる
        // ヘッダーは256バイトのスペースに書き込まれている
        let header_size = 256u64;

        reader.seek(SeekFrom::Start(header_size))?;

        // メタデータオフセットまでコンテンツセクションを読み込む
        let mut current_offset = header_size;
        
        while current_offset < header.metadata_offset {
            // ContentIdを読み込む
            let mut content_id_bytes = [0u8; 8];
            reader.read_exact(&mut content_id_bytes)?;
            let content_id = u64::from_le_bytes(content_id_bytes);
            current_offset += 8;

            // データサイズを読み込む
            let mut data_size_bytes = [0u8; 8];
            reader.read_exact(&mut data_size_bytes)?;
            let data_size = u64::from_le_bytes(data_size_bytes);
            current_offset += 8;

            // 圧縮フラグを読み込む
            let mut compressed_flag = [0u8; 1];
            reader.read_exact(&mut compressed_flag)?;
            current_offset += 1;

            // ダイジェストを読み込む
            let mut digest = [0u8; 32];
            reader.read_exact(&mut digest)?;
            current_offset += 32;

            // コンテンツマップに追加（データの開始位置を記録）
            content_map.insert(content_id, current_offset);

            // データをスキップ
            reader.seek(SeekFrom::Current(data_size as i64))?;
            current_offset += data_size;
        }

        Ok(content_map)
    }

    /// エントリ情報を読み込む
    fn read_entries(
        reader: &mut BufReader<File>,
        _entry_count: u64,
    ) -> Result<Vec<ArchiveEntry>, std::io::Error> {
        // メタデータセクション全体をVec<ArchiveEntry>としてデシリアライズ
        let entries: Vec<ArchiveEntry> = bincode::deserialize_from(reader).map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("エントリの読み込みに失敗しました: {}", e),
            )
        })?;

        Ok(entries)
    }

    /// アーカイブの整合性を検証
    ///
    /// コンテンツセクションとメタデータセクションのSHA-256チェックサムを計算し、
    /// ヘッダーに保存されているチェックサムと比較します。
    ///
    /// # エラー
    ///
    /// - チェックサムが一致しない場合
    /// - ファイルの読み込みに失敗した場合
    pub fn verify_integrity(&mut self) -> Result<(), IntegrityError> {
        use sha2::{Digest as Sha2Digest, Sha256};

        // ヘッダープレースホルダーの後からコンテンツセクションが始まる
        let header_size = 256u64;

        // チェックサム計算
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 8192];

        // コンテンツセクションとメタデータセクションをハッシュ
        self.file
            .seek(SeekFrom::Start(header_size))
            .map_err(|_| IntegrityError::CorruptedArchive)?;

        loop {
            match self.file.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => hasher.update(&buffer[..n]),
                Err(_) => return Err(IntegrityError::CorruptedArchive),
            }
        }

        let calculated_checksum: [u8; 32] = hasher.finalize().into();

        // チェックサムを比較
        if calculated_checksum != self.header.checksum {
            return Err(IntegrityError::ChecksumMismatch);
        }

        Ok(())
    }

    /// エントリ一覧を取得
    pub fn get_entries(&self) -> &[ArchiveEntry] {
        &self.entries
    }

    /// コンテンツを読み込む
    ///
    /// 指定されたコンテンツIDに対応するデータを読み込みます。
    ///
    /// # 引数
    ///
    /// * `content_id` - 読み込むコンテンツのID
    ///
    /// # 戻り値
    ///
    /// コンテンツデータ（圧縮されている場合は圧縮されたまま）
    ///
    /// # エラー
    ///
    /// - コンテンツIDが見つからない場合
    /// - ファイルの読み込みに失敗した場合
    pub fn read_content(&mut self, content_id: ContentId) -> Result<Vec<u8>, std::io::Error> {
        // コンテンツマップからオフセットを取得
        let offset = self.content_map.get(&content_id).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("ContentId {} が見つかりません", content_id),
            )
        })?;

        // データの開始位置に移動（オフセットはデータの開始位置を指している）
        self.file.seek(SeekFrom::Start(*offset))?;

        // データサイズを取得するために、ContentIdの位置に戻る
        let content_entry_offset = offset - 49; // 8(ContentId) + 8(DataSize) + 1(Flag) + 32(Digest)
        self.file.seek(SeekFrom::Start(content_entry_offset))?;

        // ContentIdをスキップ
        let mut content_id_bytes = [0u8; 8];
        self.file.read_exact(&mut content_id_bytes)?;

        // データサイズを読み込む
        let mut data_size_bytes = [0u8; 8];
        self.file.read_exact(&mut data_size_bytes)?;
        let data_size = u64::from_le_bytes(data_size_bytes);

        // 圧縮フラグとダイジェストをスキップ（既にデータの開始位置にいる）
        self.file.seek(SeekFrom::Start(*offset))?;

        // データを読み込む
        let mut data = vec![0u8; data_size as usize];
        self.file.read_exact(&mut data)?;

        Ok(data)
    }

    /// ヘッダー情報を取得
    pub fn header(&self) -> &ArchiveHeader {
        &self.header
    }
}
