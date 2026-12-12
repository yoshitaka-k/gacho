use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use getset::{Getters, Setters};
use image::ImageReader;

use crate::{error, file};

/// Image の一意な ID を発行するカウンタ
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// 画像ファイルを管理する構造体
#[derive(Clone, Getters, Setters)]
#[getset(get = "pub")]
pub struct Image {
    /// ファイルの一意な ID
    id: u64,

    /// ファイルのパス
    path: PathBuf,

    /// ファイルの相対パス
    relative_path: PathBuf,

    /// ファイルの拡張子
    extension: file::Extension,

    /// 画像ファイルの幅・高さ
    #[getset(set = "pub")]
    dimension: egui::Vec2,

    /// ファイルのバイト列
    #[getset(set = "pub")]
    bytes: Arc<[u8]>,

    /// egui のテクスチャ
    #[getset(set = "pub")]
    texture: Option<egui::TextureHandle>,

    /// アーカイブ内のファイルのインデックス
    archive_index: usize,
}

impl Image {
    /// 新しい Image を作成
    /// * `path` - ファイルのパス
    /// * `relative_path` - ドロップ基準からの相対パス
    /// * `file_name` - ファイルの名前
    /// * `return` - Image のインスタンス
    pub fn new(
        path: PathBuf,
        relative_path: PathBuf,
        dimension: Option<egui::Vec2>,
        bytes: Option<Vec<u8>>,
        archive_index: Option<usize>,
    ) -> Result<Self, error::GachoError> {
        // ファイル拡張子を取得
        let extension = if let Some(ext) = path.extension() {
            file::Extension::from_str(ext)
        } else {
            return Err(error::GachoError::file_error(
                "File extension not found".to_string(), path.clone()
            ));
        };

        // ファイルの幅・高さを取得
        let dimension = if let Some(dimension) = dimension {
            dimension
        } else if file::is_image(&path) {
            // 画像ファイルを読み込む
            let reader = ImageReader::open(&path).map_err(|e| {
                error::GachoError::from_io(e, path.clone())
            })?;

            // ファイルのフォーマットを取得
            let reader_with_format = reader.with_guessed_format().map_err(|e| {
                error::GachoError::file_error(e.to_string(), path.clone())
            })?;

            // 画像ファイルの幅・高さを取得
            let (width, height) = reader_with_format.into_dimensions().map_err(|e| {
                error::GachoError::file_error(e.to_string(), path.clone())
            })?;

            egui::Vec2::new(width as f32, height as f32)
        } else {
            egui::Vec2::ZERO
        };

        // ファイルの内容を取得
        let bytes: Arc<[u8]> = if let Some(bytes) = bytes {
            Arc::from(bytes)
        } else {
            Arc::new([])
        };

        Ok(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            path,
            relative_path,
            extension,
            dimension,
            bytes,
            texture: None,
            archive_index: archive_index.unwrap_or(0),
        })
    }

    /// 画像の URI を取得
    /// * `return` - 画像の URI
    pub fn uri(&self) -> String {
        if self.is_archive() {
            format!("bytes://{}/{}/{}",
                self.path().display(),
                self.id(),
                self.file_name(),
            )
        } else {
            format!("file://{}", self.path().display())
        }
    }

    /// ファイルのバイト列をクリア
    pub fn clear_bytes(&mut self) {
        self.bytes = Arc::new([]);
    }

    /// ファイル名を取得
    /// * `return` - ファイル名
    pub fn file_name(&self) -> std::borrow::Cow<'_, str> {
        file::file_name(&self.relative_path)
    }

    /// ファイルがアーカイブかどうかを判断
    /// * `return` - ファイルがアーカイブかどうか
    pub fn is_archive(&self) -> bool {
        matches!(self.extension, file::Extension::Zip | file::Extension::Cbz)
    }

    /// ファイルのバイト列が空かどうかを判断
    /// * `return` - ファイルのバイト列が空かどうか
    pub fn is_empty_bytes(&self) -> bool {
        self.bytes.is_empty()
    }

    /// ファイルが横長かどうかを判断
    /// * `return` - ファイルが横長かどうか
    pub fn is_landscape(&self) -> bool {
        // 横長の比率を計算して アスペクト比が 1.2 より大きい場合は横長と判断
        (self.dimension.x as f32 / self.dimension.y as f32) > 1.2
    }

    /// 指定した領域に収まる表示サイズを返す
    /// * `max` - 最大サイズ
    /// * `return` - 表示サイズ
    pub fn fit_to(&self, max: egui::Vec2) -> egui::Vec2 {
        if self.dimension.x <= 0.0 || self.dimension.y <= 0.0 {
            return max;
        }

        // 比率を計算
        let ratio = (max.x / self.dimension.x).min(max.y / self.dimension.y);

        // 比率が有限な場合は表示サイズを計算
        if ratio.is_finite() {
            self.dimension * ratio
        } else {
            max
        }
    }
}
