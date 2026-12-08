use std::path::PathBuf;
use crate::{error, file, model, job};

/// ファイルオープンダイアログを開いて選択結果を追加する
/// * `label` - フィルターのラベル
/// * `book_model` - 本のモデル
/// * `file_scan_job` - ファイルのスキャンジョブ
/// * `is_open_last_page` - 最後に読んだページを開くかどうか
/// * `return` - ファイルを開けたかどうか
pub(crate) fn file(
    label: &str,
    book_model: &mut model::Book,
    file_scan_job: &mut job::FileScanJob,
    is_open_last_page: bool,
) -> error::Result<bool> {
    let extensions = file::Extension::to_archive_vec();

    // ファイルを選択
    let path = rfd::FileDialog::new()
        .add_filter(label, &extensions)
        .pick_file();

    // ファイルを追加
    open_path(
        path,
        book_model,
        file_scan_job,
        is_open_last_page,
    )
}

/// フォルダオープンダイアログを開いて選択結果を追加する
/// * `label` - フィルターのラベル
/// * `book_model` - 本のモデル
/// * `file_scan_job` - ファイルのスキャンジョブ
/// * `is_open_last_page` - 最後に読んだページを開くかどうか
/// * `return` - ファイルを開けたかどうか
pub(crate) fn folder(
    label: &str,
    book_model: &mut model::Book,
    file_scan_job: &mut job::FileScanJob,
    is_open_last_page: bool,
) -> error::Result<bool> {
    let extensions = file::Extension::to_archive_vec();

    // フォルダを選択
    let path = rfd::FileDialog::new()
        .add_filter(label, &extensions)
        .pick_folder();

    // ファイルを追加
    open_path(
        path,
        book_model,
        file_scan_job,
        is_open_last_page,
    )
}

/// ドロップされたファイルを処理
/// * `dropped_files` - ドロップされたファイル
/// * `book_model` - 本のモデル
/// * `file_scan_job` - ファイルのスキャンジョブ
/// * `is_open_last_page` - 最後に読んだページを開くかどうか
/// * `return` - ファイルを開けたかどうか
pub(crate) fn drop(
    dropped_files: Vec<PathBuf>,
    book_model: &mut model::Book,
    file_scan_job: &mut job::FileScanJob,
    is_open_last_page: bool,
) -> error::Result<bool> {
    let Some(file) = dropped_files.first() else {
        return Ok(false);
    };

    // ファイルを追加
    open_path(
        Some(file.to_path_buf()),
        book_model,
        file_scan_job,
        is_open_last_page,
    )
}

/// OS の「このアプリで開く」やコマンドライン引数のファイルを処理
/// * `path` - ファイルのパス
/// * `book_model` - 本のモデル
/// * `file_scan_job` - ファイルのスキャンジョブ
/// * `is_open_last_page` - 最後に読んだページを開くかどうか
/// * `return` - ファイルを開けたかどうか
pub(crate) fn launch(
    path: PathBuf,
    book_model: &mut model::Book,
    file_scan_job: &mut job::FileScanJob,
    is_open_last_page: bool,
) -> error::Result<bool> {
    // ファイルを追加
    open_path(
        Some(path),
        book_model,
        file_scan_job,
        is_open_last_page,
    )
}

/// ファイルを追加
/// * `path` - ファイルのパス
/// * `book_model` - 本のモデル
/// * `file_scan_job` - ファイルのスキャンジョブ
/// * `is_open_last_page` - 最後に読んだページを開くかどうか
/// * `return`: ファイルを開けたかどうか
fn open_path(
    path: Option<PathBuf>,
    book_model: &mut model::Book,
    file_scan_job: &mut job::FileScanJob,
    is_open_last_page: bool,
) -> error::Result<bool> {
    let Some(path) = path else {
        return Ok(false);
    };

    // 最後に読んだページを取得
    let books_last_index = if is_open_last_page {
        book_model.get_all()?
    } else {
        Vec::<(PathBuf, usize)>::new()
    };

    // ファイルを追加
    file_scan_job.run(path, books_last_index);

    Ok(true)
}
