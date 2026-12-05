//! アーカイブ内の画像バイト列を取得するジョブ

use std::sync::{mpsc, Arc};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::panic::{catch_unwind, AssertUnwindSafe};
use crate::{error, file, job};

// ジョブの世代の初期値
const GENERATION_INIT: u64 = 0;
// ジョブの世代の加算数
const GENERATION_STEP: u64 = 1;

/// 画像読み込みジョブ
pub(crate) struct LoadJob {
    /// コンテキスト
    ctx: egui::Context,

    /// ジョブ結果を送信するチャネル
    result_tx: mpsc::Sender<(u64, usize, Vec<u8>)>,
    /// ジョブ結果を受信するチャネル
    result_rx: mpsc::Receiver<(u64, usize, Vec<u8>)>,

    /// ジョブ実行世代
    generation: Arc<AtomicU64>,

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
            generation: Arc::new(AtomicU64::new(GENERATION_INIT)),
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

        // 世代トークンを作成
        let token: job::GenToken = job::GenToken {
            generation: self.generation.load(Ordering::Relaxed),
            current: Arc::clone(&self.generation),
        };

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

            // キャンセルされていた場合は処理を終了
            if token.is_canceled() { return; }

            // ジョブ結果を送信
            let _ = result_tx.send((token.generation, index, bytes));

            // 再描画を要求
            ctx.request_repaint();
        });
    }

    /// ジョブ結果を受信
    /// * `files` - ファイルのインスタンス
    pub fn result(&self, files: &mut file::OpenFiles) {
        // ジョブ結果を受信（インデックス, 画像）
        while let Ok((generation, index, bytes)) = self.result_rx.try_recv() {
            // 世代が一致していない場合は処理を終了
            if generation != self.generation.load(Ordering::Relaxed) { continue; }

            // 画像の読み込みを反映
            files.image_load_result(index, bytes);
        }
    }

    /// ジョブをキャンセル
    pub fn stop_running(&self) {
        // ジョブ実行世代を更新
        self.generation.fetch_add(GENERATION_STEP, Ordering::Relaxed);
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
