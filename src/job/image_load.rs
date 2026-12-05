//! アーカイブ内の画像バイト列を取得するジョブ

use std::sync::{mpsc, Arc};
use std::sync::atomic::{AtomicU64, Ordering};
use std::panic::{catch_unwind, AssertUnwindSafe};
use crate::{error, file, job};

/// ジョブの世代の初期値
const GENERATION_INIT: u64 = 0;
/// ジョブの世代の加算数
const GENERATION_STEP: u64 = 1;

/// ジョブ実行中カウントの加算数
const RUNNING_COUNT_STEP: u64 = 1;
/// ジョブ実行中カウントの最大値
const RUNNING_COUNT_MAX: u64 = 3;

/// 画像読み込みジョブ
pub(crate) struct LoadJob {
    /// コンテキスト
    ctx: egui::Context,

    /// ジョブ結果を送信するチャネル
    result_tx: mpsc::Sender<(u64, job::LoadResult)>,
    /// ジョブ結果を受信するチャネル
    result_rx: mpsc::Receiver<(u64, job::LoadResult)>,

    /// ジョブ実行世代
    generation: Arc<AtomicU64>,

    /// ジョブ実行中フラグ
    running_count: Arc<AtomicU64>,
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
            running_count: Arc::new(AtomicU64::new(0)),
        }
    }

    /// ジョブを実行
    /// * `files` - ファイルのインスタンス
    /// * `index` - ファイルのインデックス
    pub fn run(&mut self,
        files: &mut file::OpenFiles,
        load_token: &mut job::LoadToken,
    ) {
        for item in load_token.items_mut() {
            // タスクが実行済みの場合はスキップ
            if item.is_running() { continue; }

            // 実行カウントが最大値を超えている場合はスキップ
            if !self.can_spawn() { continue; }

            let index = *item.index();

            // 本のファイル数がインデックスより小さい場合はスキップ
            if files.book_len() <= index { continue; }

            // 本の画像を取得
            let book = files.book();
            let image = book.get_image_by_index(index).cloned();
            let Some(image) = image else { continue; };

            // アーカイブでない場合はスキップ
            if !image.is_archive() || !image.is_empty_bytes() { continue; }

            // file::Archive を取得
            let Some(archive) = book.archive() else {
                log::error!("archive not found.");
                continue;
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

            // 実行カウントを増加
            set_running_add(&self.running_count);
            let running_count = Arc::clone(&self.running_count);

            // タスクを実行中に設定
            item.set_running(true);

            // ジョブを実行
            std::thread::spawn(move || {
                // アーカイブからファイルのバイト列を取得
                let result = catch_unwind(AssertUnwindSafe(|| {
                    let mut archive = archive.lock().map_err(|_| {
                        error::GachoError::lock_poisoned()
                    })?;

                    archive.get_bytes(*image.archive_index())
                }));

                let result = match result {
                    // ファイルのバイト列を取得
                    Ok(Ok(bytes)) => job::LoadResult::Found { index, bytes },
                    // get_bytes() 失敗
                    Ok(Err(e)) => job::LoadResult::Failed { index, error: e.to_string() },
                    // クロージャ内でパニック
                    Err(_) => job::LoadResult::Failed { index, error: "panic error.".to_string() },
                };

                // 実行カウントを減少
                set_running_sub(&running_count);

                // キャンセルされていた場合は処理を終了
                if token.is_canceled() { return; }

                // ジョブ結果を送信
                let _ = result_tx.send((token.generation, result));

                // 再描画を要求
                ctx.request_repaint();
            });
        }
    }


    /// ジョブ結果を受信
    /// * `files` - ファイルのインスタンス
    /// * `token` - 画像読み込みトークン
    pub fn result(&self,
        files: &mut file::OpenFiles,
        token: &mut job::LoadToken,
    ) {
        // ジョブ結果を受信
        while let Ok((generation, result)) = self.result_rx.try_recv() {
            // 世代が一致していない場合はスキップ
            if generation != self.generation.load(Ordering::Relaxed) { continue; }

            // 画像の読み込みを反映
            files.image_load_result(result, token);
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
    /// ジョブ実行中カウントが最大値を超えているかどうか
    /// * `return` - 最大カウント内かどうか
    fn can_spawn(&self) -> bool {
        self.running_count.load(Ordering::Relaxed) < RUNNING_COUNT_MAX
    }
}

/// ジョブ実行中カウントを増加
///
/// spawn() で実行したスレッドでは、スレッドローカルな変数を使用することができないため、
/// ジョブ実行中カウントを共有変数で管理する。
///
/// * `running_count` - ジョブ実行中カウント
fn set_running_add(running_count: &AtomicU64) {
    running_count.fetch_add(RUNNING_COUNT_STEP, Ordering::Release);
}

/// ジョブ実行中カウントを減算
/// * `running_count` - ジョブ実行中カウント
fn set_running_sub(running_count: &AtomicU64) {
    running_count.fetch_sub(RUNNING_COUNT_STEP, Ordering::Release);
}
