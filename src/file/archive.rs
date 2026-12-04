use std::path::{Path, PathBuf};
use std::fs::File;
use std::io::{Cursor, Read, BufReader};
use getset::{Getters, Setters};
use image::ImageReader;

use crate::{error, file};

// アーカイブヘッダーのバイト数
// JPEG の巨大 EXIF 用に大きめに設定
const HEADER_BYTES: u64 = 256 * 1024;

/// アーカイブ内のファイル
#[derive(Clone, Getters, Setters)]
#[getset(get = "pub")]
pub(crate) struct ArchiveFile {
    /// ファイルのインデックス
    index: usize,

    /// ファイルの相対パス
    relative_path: PathBuf,

    /// ファイルの幅・高さ
    #[getset(set = "pub")]
    dimension: egui::Vec2,

    /// ファイルのバイト列
    #[getset(set = "pub")]
    bytes: Vec<u8>,
}

#[derive(Clone, Getters, Setters)]
#[getset(get = "pub")]
pub(crate) struct Archive {
    /// アーカイブ
    archive: Option<zip::ZipArchive<Cursor<Vec<u8>>>>,

    /// アーカイブ内のファイル
    files: Vec<ArchiveFile>,

    /// アーカイブ内のファイル数
    len: usize,
}

/// public methods
impl Archive {
    /// 新しいアーカイブを作成
    /// * `return` - アーカイブのインスタンス
    pub(crate) fn new() -> Self {
        Self {
            archive: None,
            files: Vec::new(),
            len: 0,
        }
    }

    /// アーカイブを展開する
    ///
    /// アーカイブ内のファイルの情報（ファイル名、幅・高さ、バイト列）を取得する
    /// バイト列は画像を表示する際に展開するタイミングで取得するため、ここでは取得しない
    ///
    /// * `path` - アーカイブのパス
    /// * `return` - アーカイブを展開した結果
    pub fn get_info(&mut self, path: &Path) -> error::Result<()> {
        let file = File::open(path).map_err(|e| {
            error::GachoError::from_io(e, path.to_path_buf())
        })?;

        let mut reader = BufReader::new(file);
        let mut buffer = Vec::new();

        // アーカイブファイルを読み込む
        reader.read_to_end(&mut buffer).map_err(|e| {
            error::GachoError::archive_error(
                format!("Failed to read archive file: {}", e),
            )
        })?;

        // アーカイブを作成する
        let mut archive = zip::ZipArchive::new(Cursor::new(buffer)).map_err(|e| {
            error::GachoError::archive_error(
                format!("Failed to create archive: {}", e),
            )
        })?;

        // アーカイブのファイル数を取得する
        self.len = archive.len();

        // アーカイブのファイルを取得する
        // bytes 以外のデータを取得する（bytes はファイルを指定した時に取得する）
        for i in 0..self.len {
            let mut file = archive.by_index(i).map_err(|e| {
                error::GachoError::archive_error(
                    format!("Failed to get file from archive: {}", e),
                )
            })?;

            // ファイルがディレクトリの場合はスキップする
            if file.is_dir() { continue; }

            // zipファイル内の相対パス付きファイル名を取得する
            let relative_path = PathBuf::from(self.decode_raw(file.name_raw()));
            let path = relative_path.clone();

            // ファイルが隠しファイルかどうかをチェックする
            if file::is_hidden_entry(&path) { continue; }
            // ファイルが画像でない場合はスキップする
            if !file::is_image(&path.to_path_buf()) { continue; }

            // アーカイブ内のファイルのヘッダーの HEADER_BYTES 数を取得する
            let mut header = Vec::new();
            (&mut file).take(HEADER_BYTES).read_to_end(&mut header).map_err(|e| {
                error::GachoError::archive_error(
                    format!("Failed to read header: {}", e),
                )
            })?;

            // ファイルのヘッダーのバイト列から画像の幅・高さを取得する
            let dimension = match ImageReader::new(Cursor::new(header)).with_guessed_format() {
                Ok(reader) => match reader.into_dimensions() {
                    Ok((width, height)) => egui::Vec2::new(width as f32, height as f32),
                    Err(_) => egui::Vec2::ZERO,
                },
                Err(_) => egui::Vec2::ZERO,
            };

            self.files.push(ArchiveFile {
                index: i,
                relative_path,
                dimension,
                bytes: Vec::new(),
            });
        }

        // ファイルを名前でソートする
        self.sort();

        // アーカイブを保存する
        self.archive = Some(archive);

        Ok(())
    }

    /// アーカイブファイルを取得する
    /// * `index` - アーカイブ内のファイルのインデックス
    /// * `return` - ファイルのバイト列と幅・高さ
    pub fn get_bytes(&mut self, index: usize) -> error::Result<(Vec<u8>, egui::Vec2)> {
        // アーカイブファイルを取得する
        let archive_file = self.files.iter_mut()
            .find(|f| f.index == index)
            .ok_or_else(|| error::GachoError::index_error(index))?;

        if !archive_file.bytes.is_empty() {
            return Ok((archive_file.bytes.clone(), *archive_file.dimension()));
        }

        // アーカイブを取得する
        let archive = self.archive.as_mut().ok_or_else(
            || error::GachoError::archive_error("archive not loaded")
        )?;

        // アーカイブからファイルを取得する
        let mut file = archive.by_index(index).map_err(|e| {
            error::GachoError::archive_error(
                format!("Failed to get file from archive: {}", e),
            )
        })?;

        if file.is_dir() {
            return Err(error::GachoError::archive_error("file is a directory"));
        }

        // アーカイブファイルから画像のバイト列を取得
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|e| {
            error::GachoError::archive_error(
                format!("Failed to read file from archive: {}", e),
            )
        })?;

        // ファイルのバイト列を設定
        archive_file.set_bytes(bytes.clone());

        Ok((bytes, *archive_file.dimension()))
    }
}

/// private methods
impl Archive {
    /// ファイルを名前でソートする
    fn sort(&mut self) {
        let mut temp_paths = Vec::new();
        for file in &self.files {
            temp_paths.push(file.relative_path.clone());
        }

        let sorted_paths = file::sort_path(&temp_paths);

        let mut sorted_files: Vec<ArchiveFile> = Vec::new();
        for path in &sorted_paths {
            let file = self.files.iter().find(|f| f.relative_path == *path).unwrap();
            sorted_files.push(file.clone());
        }

        self.files = sorted_files;
    }

    /// テキストをデコードする
    /// * `raw` - デコードするテキストのバイト列
    /// * `return` - デコードしたテキスト
    fn decode_raw(&self, raw: &[u8]) -> String {
        // utf-8 でデコードできる場合は utf-8 でデコード
        if let Ok(name) = str::from_utf8(raw) {
            return name.to_string();
        }

        // utf-8 でデコードできない場合は Shift-JIS でデコード
        let (decoded, _, errors) = encoding_rs::SHIFT_JIS.decode(raw);
        if !errors {
            return decoded.to_string();
        }

        // utf-8 でも、Shift-JIS でもデコードできない場合はバイト列をそのまま返す
        String::from_utf8_lossy(raw).to_string()
    }
}
