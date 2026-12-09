mod token;
mod file_scan;
mod book_scan;
mod archive_load;

pub(crate) use token::GenToken;
pub(crate) use token::LoadToken;
pub(crate) use token::{keep_indices, unloaded_indices};
pub(crate) use file_scan::ScanJob as FileScanJob;
pub(crate) use book_scan::ScanJob as BookScanJob;
pub(crate) use archive_load::LoadJob as ArchiveLoadJob;

use std::path::PathBuf;
use crate::file;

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

pub(crate) enum LoadResult {
    Found { index: usize, bytes: Vec<u8> },
    Failed { index: usize, error: String },
}
