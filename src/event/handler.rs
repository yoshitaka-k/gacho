use crate::{error, event, state, job, lang, model};
use crate::event::{open, button};

/// イベントを処理
/// * `ctx` - コンテキスト
/// * `state` - 状態
/// * `job` - ジョブ
/// * `book_model` - 本のモデル
/// * `action` - イベント
/// * `return` - 結果
pub(crate) fn handle(
    ctx: &egui::Context,
    state: &mut state::State,
    job: &mut state::Job,
    book_model: &mut model::Book,
    action: event::EventAction,
) -> error::Result<event::ActionResult> {
    match action {
        // ファイルダイアログを開くイベント
        event::EventAction::FilesOpen => {
            let result = open::file(
                lang::current().file_dialog.archive,
                book_model,
                &mut job.file_scan_job,
                *state.config.open_last_page(),
            )?;
            open_result(result, &mut state.archive_load_token, &mut job.archive_load_job)
        }
        // フォルダダイアログを開くイベント
        event::EventAction::FolderOpen => {
            let result = open::folder(
                lang::current().file_dialog.archive,
                book_model,
                &mut job.file_scan_job,
                *state.config.open_last_page(),
            )?;
            open_result(result, &mut state.archive_load_token, &mut job.archive_load_job)
        }
        // ドラッグ&ドロップされたファイルを処理
        event::EventAction::DropOpen(files) => {
            let result = open::drop(
                files,
                book_model,
                &mut job.file_scan_job,
                *state.config.open_last_page(),
            )?;

            // ウィンドウを前面に
            ctx.send_viewport_cmd_to(
                egui::ViewportId::ROOT,
                egui::ViewportCommand::Focus,
            );

            open_result(result, &mut state.archive_load_token, &mut job.archive_load_job)
        }
        // 閉じるボタンイベント
        event::EventAction::Close => {
            // 開いている本を閉じる
            button::book_close(
                &mut state.files,
                &mut state.archive_load_token,
                &mut state.image_load_token,
                job,
            );
            Ok(event::ActionResult::None)
        }
        // 設定ウィンドウを開くイベント
        event::EventAction::SettingOpen(pos) => {
            button::setting_open(&mut state.setting_token, pos);
            Ok(event::ActionResult::None)
        }
        // 設定ウィンドウを閉じるイベント
        event::EventAction::SettingClose => {
            state.setting_token.open = false;
            Ok(event::ActionResult::None)
        }
        // 左矢印ボタンイベント
        event::EventAction::Left => {
            match state.files.left_page(&state.config) {
                Ok((_, prev_library)) => {
                    if let Err(e) = book_move_result(state, job, book_model, prev_library) {
                        state.error_token.show(e);
                    }
                }
                Err(e) => state.error_token.show(e)
            }
            Ok(event::ActionResult::SaveLastPage)
        }
        // 右矢印ボタンイベント
        event::EventAction::Right => {
            match state.files.right_page(&state.config) {
                Ok((_, next_library)) => {
                    if let Err(e) = book_move_result(state, job, book_model, next_library) {
                        state.error_token.show(e);
                    }
                }
                Err(e) => state.error_token.show(e)
            }
            Ok(event::ActionResult::SaveLastPage)
        }
        // 左端ボタンイベント
        event::EventAction::Leftmost => {
            match state.files.leftmost_page(&state.config) {
                Ok((_, prev_library)) => {
                    if let Err(e) = book_move_result(state, job, book_model, prev_library) {
                        state.error_token.show(e);
                    }
                }
                Err(e) => state.error_token.show(e)
            }
            Ok(event::ActionResult::SaveLastPage)
        }
        // 右端ボタンイベント
        event::EventAction::Rightmost => {
            match state.files.rightmost_page(&state.config) {
                Ok((_, next_library)) => {
                    if let Err(e) = book_move_result(state, job, book_model, next_library) {
                        state.error_token.show(e);
                    }
                }
                Err(e) => state.error_token.show(e)
            }
            Ok(event::ActionResult::SaveLastPage)
        }
        // スライダーイベント
        event::EventAction::Slider(index) => {
            state.files.set_current_spread(index);
            Ok(event::ActionResult::SaveLastPage)
        }
        // アップデート確認ボタンイベント
        event::EventAction::CheckForUpdate => {
            job.update_job.run(&mut state.update_token);
            Ok(event::ActionResult::None)
        }
    }
}

/// アクション結果を返す
/// * `result` - ファイルを開けたかどうか
/// * `return` - アクション結果
fn open_result(
    result: bool,
    token: &mut job::LoadToken,
    archive_load_job: &mut job::ArchiveLoadJob,
) -> error::Result<event::ActionResult> {
    if result {
        // 画像読み込みジョブを停止
        archive_load_job.stop_running();

        // 画像読み込みトークンをクリア
        token.clear();

        Ok(event::ActionResult::OpenFileSuccess)
    } else {
        Ok(event::ActionResult::None)
    }
}

/// 本を移動するかどうかを処理
/// * `state` - 状態
/// * `job` - ジョブ
/// * `book_model` - 本のモデル
/// * `is_move` - 前後の本を読み込むかどうか
/// * `return` - 結果
fn book_move_result(
    state: &mut state::State,
    job: &mut state::Job,
    book_model: &mut model::Book,
    is_move: bool,
) -> error::Result<bool> {
    if !is_move { return Ok(false); }

    // 本読み込みジョブを停止
    job.book_scan_job.stop_running();

    // アーカイブ読み込みジョブを停止
    job.archive_load_job.stop_running();

    // 画像読み込みジョブを停止
    job.image_load_job.stop_running();

    // 画像読み込みトークンをクリア
    state.archive_load_token.clear();
    state.image_load_token.clear();

    // 現在の本を取得
    let Some(path) = state.files.current_library_path() else {
        return Ok(false);
    };

    // 最後に読んだページインデックスを取得
    let last_index = if *state.config.open_last_page() {
        book_model.get_index_by_path(&path)?
    } else {
        None
    };

    // ジョブを実行
    job.book_scan_job.run(path.to_path_buf(), last_index);

    Ok(true)
}
