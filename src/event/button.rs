use crate::{state, file, job};

/// 設定ダイアログを開く
/// * `setting_token` - 設定ダイアログを開くためのトークン
/// * `pos` - 設定ダイアログの表示位置
pub(crate) fn setting_open(
    setting_token: &mut state::SettingToken,
    pos: Option<egui::Pos2>,
) {
    // 設定ダイアログのタブを設定
    setting_token.tab = state::SettingTab::General;

    // 設定ダイアログの表示位置を設定
    setting_token.pos = pos;

    // 設定ダイアログを開く
    setting_token.open = true;
}

/// 本を閉じる
/// * `files` - 開いている本
/// * `archive_load_token` - アーカイブ読み込みトークン
/// * `image_load_token` - 画像読み込みトークン
/// * `job` - ジョブ
pub(crate) fn book_close(
    files: &mut file::OpenFiles,
    archive_load_token: &mut job::LoadToken,
    image_load_token: &mut job::LoadToken,
    job: &mut state::Job,
) {
    // ファイル読み込みジョブを停止
    job.file_scan_job.stop_running();

    // 本読み込みジョブを停止
    job.book_scan_job.stop_running();

    // アーカイブ読み込みジョブを停止
    job.archive_load_job.stop_running();

    // 画像読み込みジョブを停止
    job.image_load_job.stop_running();

    // コンテキストの画像を忘れる
    job.archive_load_job.forget_all(files);

    // 画像読み込みトークンをクリア
    archive_load_token.clear();
    image_load_token.clear();

    // 開いている本を閉じる
    files.clear();
}
