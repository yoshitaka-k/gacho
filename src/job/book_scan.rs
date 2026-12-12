//! 卷切り替えのときに、Book を作成するジョブ

use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::sync::atomic::{AtomicU64, Ordering};
use crate::{state, job, file};

// ジョブの世代の初期値
const GENERATION_INIT: u64 = 0;
// ジョブの世代の加算数
const GENERATION_STEP: u64 = 1;

/// 本スキャンジョブ
pub(crate) struct ScanJob {
    /// コンテキスト
    ctx: egui::Context,

    /// ジョブ結果を送信するチャネル
    result_tx: mpsc::Sender<(u64, job::BookScanResult)>,
    /// ジョブ結果を受信するチャネル
    result_rx: mpsc::Receiver<(u64, job::BookScanResult)>,

    /// ジョブ実行世代
    generation: Arc<AtomicU64>,

    /// ジョブ実行中のカウント
    running_count: Arc<AtomicU64>,
}

impl ScanJob {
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
    /// * `path` - ファイルパス
    /// * `last_index` - 最後に読んだインデックス
    pub fn run(&self,
        path: PathBuf,
        last_index: Option<usize>
    ) {
        // 世代トークンを作成
        let token: job::GenToken = job::GenToken {
            generation: self.generation.load(Ordering::Relaxed),
            current: Arc::clone(&self.generation),
        };

        // コンテキストと結果送信チャネルをクローン
        let ctx = self.ctx.clone();
        let result_tx = self.result_tx.clone();

        // ジョブ実行中のカウントを増やす
        self.running_count.fetch_add(GENERATION_STEP, Ordering::Relaxed);
        let running_count = Arc::clone(&self.running_count);

        // ジョブを実行
        std::thread::spawn(move || {
            // ベースディレクトリを取得
            let base_dir = path.parent().unwrap_or(&path).to_path_buf();

            // 本を作成
            let mut book = file::Book::new();

            // 本を作成
            let _ = book.build_entries(&token, path.clone(), &base_dir);

            let result = if book.is_empty() {
                job::BookScanResult::Failed {
                    path,
                    error: "book is empty".to_string(),
                }
            } else {
                job::BookScanResult::Found {
                    book,
                    index: last_index,
                }
            };

            // ジョブ結果を送信
            let _ = result_tx.send((token.generation, result));

            // ジョブ実行中のカウントを減らす
            running_count.fetch_sub(1, Ordering::Relaxed);

            // 再描画を要求
            ctx.request_repaint();
        });
    }

    /// ジョブ結果を受信
    /// * `state` - アプリケーションの状態
    /// * `archive_load_job` - アーカイブ読み込みジョブ
    /// * `image_load_job` - 画像読み込みジョブ
    pub fn result(&self,
        state: &mut state::State,
        archive_load_job: &mut job::ArchiveLoadJob,
        image_load_job: &mut job::ImageLoadJob,
    ) {
        // ジョブ結果を受信
        while let Ok((generation, result)) = self.result_rx.try_recv() {
            if generation != self.generation.load(Ordering::Relaxed) { continue; }

            // ジョブ結果を反映
            state.files.book_scan_result(
                &state.config,
                result,
                &mut state.archive_load_token,
                archive_load_job,
                image_load_job,
            );
        }
    }

    /// ジョブをキャンセル
    pub fn stop_running(&self) {
        // ジョブ実行世代を更新
        self.generation.fetch_add(GENERATION_STEP, Ordering::Relaxed);
    }
}
