//! アーカイブ内の画像バイト列を取得するジョブ

use std::sync::{mpsc, Arc};
use std::sync::atomic::{AtomicBool, Ordering};
use std::panic::{catch_unwind, AssertUnwindSafe};
use crate::{file, error};

/// 画像読み込みジョブ
pub(crate) struct LoadJob {
    /// コンテキスト
    ctx: egui::Context,

    /// ジョブ結果を送信するチャネル
    result_tx: mpsc::Sender<(usize, Vec<u8>)>,
    /// ジョブ結果を受信するチャネル
    result_rx: mpsc::Receiver<(usize, Vec<u8>)>,

    /// ジョブ実行中フラグ
    running_bool: Arc<AtomicBool>,
}

/// public methods
impl LoadJob {
    /// 新しいジョブを作成
    /// * `ctx` - コンテキスト
    /// * `return` - ジョブインスタンス
    pub fn new(ctx: egui::Context) -> Self {
        let (result_tx, result_rx) = mpsc::channel();
        Self {
            ctx,
            result_tx,
            result_rx,
            running_bool: Arc::new(AtomicBool::new(false)),
        }
    }

    /// ジョブを実行
    /// * `files` - ファイルのインスタンス
    /// * `index` - ファイルのインデックス
    pub fn run(&mut self,
        files: &mut file::OpenFiles,
        index: Option<usize>,
    ) {
        // ジョブが実行可能でない場合は処理を終了
        if self.is_running() { return; }

        // ファイルのインデックスがない場合は処理を終了
        let Some(index) = index else { return; };

        // 本のファイル数がインデックスより小さい場合は処理を終了
        if files.book_len() <= index { return; }

        // 本の画像を取得
        let book = files.book();
        let image = book.get_image_by_index(index).cloned();
        let Some(image) = image else { return; };

        // アーカイブでない場合は処理を終了
        if !image.is_archive() || !image.is_empty_bytes() { return; }

        // file::Archive を取得
        let Some(archive) = book.archive() else {
            log::error!("archive not found.");
            return;
        };
        let archive = Arc::clone(archive);

        // コンテキストと結果送信チャネルをクローン
        let ctx = self.ctx.clone();
        let result_tx = self.result_tx.clone();

        // ジョブ実行中フラグを立てる
        set_running(&self.running_bool, true);
        let running_bool = Arc::clone(&self.running_bool);

        // ジョブを実行
        std::thread::spawn(move || {
            // アーカイブからファイルのバイト列を取得
            let result = catch_unwind(AssertUnwindSafe(|| {
                let mut archive = archive.lock().map_err(|_| {
                    error::GachoError::lock_poisoned()
                })?;

                archive.get_bytes(*image.archive_index())
            }));

            let bytes = match result {
                // ファイルのバイト列を取得
                Ok(Ok(bytes)) => bytes,
                // get_bytes() 失敗
                Ok(Err(e)) => {
                    // ジョブ実行中フラグを降ろす
                    set_running(&running_bool, false);

                    log::error!("archive get bytes error: {}", e);
                    return;
                }
                // クロージャ内でパニック
                Err(_) => {
                    // ジョブ実行中フラグを降ろす
                    set_running(&running_bool, false);

                    log::error!("archive get bytes panic error.");
                    return;
                }
            };

            // ジョブ実行中フラグを降ろす
            set_running(&running_bool, false);

            // ジョブ結果を送信
            let _ = result_tx.send((index, bytes));

            // 再描画を要求
            ctx.request_repaint();
        });
    }

    /// ジョブ結果を受信
    /// * `files` - ファイルのインスタンス
    pub fn result(&self, files: &mut file::OpenFiles) {
        // ジョブ結果を受信（インデックス, 画像）
        while let Ok((index, bytes)) = self.result_rx.try_recv() {
            files.image_load_result(index, bytes);
        }
    }
}

/// private methods
impl LoadJob {
    /// ジョブ実行中かどうか
    /// * `return` - ジョブ実行中かどうか
    fn is_running(&self) -> bool {
        self.running_bool.load(Ordering::Relaxed)
    }
}

/// ジョブ実行中フラグを設定
///
/// spawn() で実行したスレッドでは、スレッドローカルな変数を使用することができないため、
/// ジョブ実行中フラグを共有変数で管理する。
///
/// * `running_bool` - ジョブ実行中フラグ
/// * `value` - ジョブ実行中フラグの値
fn set_running(running_bool: &AtomicBool, value: bool) {
    running_bool.store(value, Ordering::Release);
}
