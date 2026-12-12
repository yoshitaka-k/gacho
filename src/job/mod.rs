mod token;
mod file_scan;
mod book_scan;
mod archive_load;
mod image_load;

pub(crate) use token::GenToken;
pub(crate) use token::LoadToken;
pub(crate) use file_scan::ScanJob as FileScanJob;
pub(crate) use book_scan::ScanJob as BookScanJob;
pub(crate) use archive_load::LoadJob as ArchiveLoadJob;
pub(crate) use image_load::LoadJob as ImageLoadJob;

use std::path::PathBuf;
use crate::{config, file};

/// ファイルスキャン結果
/// * `Found` - ライブラリ、ライブラリのインデックス、本インスタンスと、開くページインデックス
/// * `Failed` - ファイルが見つからなかった
pub(crate) enum FileScanResult {
    Found {
        library: file::Library,
        volume: Option<usize>,
        book: file::Book,
        index: Option<usize>,
    },
    Failed { path: PathBuf, error: String },
}

/// 本スキャン結果
/// * `Found` - 本インスタンスと、開くページインデックス
/// * `Failed` - 本が見つからなかった
pub(crate) enum BookScanResult {
    Found { book: file::Book, index: Option<usize> },
    Failed { path: PathBuf, error: String },
}

/// 画像読み込み結果
/// * `Found` - 画像のインデックスと、ピクセル配列
/// * `Failed` - 画像が見つからなかった
pub(crate) enum ArchiveLoadResult {
    Found { index: usize, bytes: Vec<u8> },
    Failed { index: usize, error: String },
}

/// 画像読み込み結果
/// * `Found` - 画像のインデックスと、ピクセル配列
/// * `Failed` - 画像が見つからなかった
pub(crate) enum ImageLoadResult {
    Found { index: usize, color_image: egui::ColorImage },
    Failed { index: usize, error: String },
}

/// 読み込み済みページのインデックスを取得
/// * `config` - 設定
/// * `files` - ファイルのインスタンス
/// * `return` - 読み込み済みページのインデックス
pub(crate) fn keep_indices(
    config: &config::Config,
    files: &mut file::OpenFiles,
) -> Vec<usize> {
    let mut indices = Vec::new();

    // 先読みページから読み込み済みページを取得
    for index in preload_indices(config, files) {
        if !files.is_index_loaded(index) { continue; }

        indices.push(index);
    }

    indices
}

/// 未読み込みページのインデックスを取得
/// * `config` - 設定
/// * `files` - ファイルのインスタンス
/// * `return` - 未読み込みページのインデックス
pub(crate) fn unloaded_indices(
    config: &config::Config,
    files: &mut file::OpenFiles,
) -> Vec<usize> {
    let mut indices = Vec::new();

    // 先読みページから未読み込みページを取得
    for index in preload_indices(config, files) {
        if files.is_index_loaded(index) { continue; }

        indices.push(index);
    }

    indices
}

/// テクスチャ化されていないページのインデックスを取得
/// * `config` - 設定
/// * `files` - ファイルのインデックス
/// * `return` - テクスチャ化されていないページのインデックス
pub(crate) fn untextured_indices(
    config: &config::Config,
    files: &mut file::OpenFiles,
) -> Vec<usize> {
    let mut indices = Vec::new();

    for index in preload_indices(config, files) {
        // テクスチャ化されているページはスキップ
        if files.is_index_textured(index) { continue; }

        // アーカイブでバイト列が空のページはスキップ
        if files.is_index_archived(index) { continue; }

        indices.push(index);
    }

    indices
}

/// 先読みするページのインデックスを取得
/// * `config` - 設定
/// * `files` - ファイルのインスタンス
/// * `return` - 先読みするページのインデックス
fn preload_indices(
    config: &config::Config,
    files: &mut file::OpenFiles,
) -> Vec<usize> {
    let mut indices = Vec::new();

    // 現在のページを先読み
    for index in files.current_spread_index(None) {
        // 画像読み込みトークンに追加
        indices.push(index);
    }

    // 先読みするページ数を取得
    for i in 1..=*config.preloading() {
        // 前のページを先読み
        for index in files.current_spread_index(Some(i as isize)) {
            indices.push(index);
        }

        // 後のページを先読み
        for index in files.current_spread_index(Some(-(i as isize))) {
            indices.push(index);
        }
    }

    indices
}
