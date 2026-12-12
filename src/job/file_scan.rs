//! ファイルを開いたときに、Library と Book を作成するジョブ

use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::sync::atomic::{AtomicU64, Ordering};
use std::panic::{catch_unwind, AssertUnwindSafe};
use crate::{state, job, file};

// ジョブの世代の初期値
const GENERATION_INIT: u64 = 0;
// ジョブの世代の加算数
const GENERATION_STEP: u64 = 1;

/// ファイルスキャンジョブ
pub(crate) struct ScanJob {
    /// コンテキスト
    ctx: egui::Context,

    /// ジョブ結果を送信するチャネル
    result_tx: mpsc::Sender<(u64, job::FileScanResult)>,
    /// ジョブ結果を受信するチャネル
    result_rx: mpsc::Receiver<(u64, job::FileScanResult)>,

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
    /// * `books_last_index` - 最後に読んだページインデックス
    pub fn run(&self,
        path: PathBuf,
        books_last_index: Vec<(PathBuf, usize)>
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

            // ライブラリを作成
            let mut library = file::Library::new();
            // 本を作成
            let mut book = file::Book::new();

            let library_result = catch_unwind(AssertUnwindSafe(|| {
                // ライブラリを作成
                library.build_entries(path.clone())
            }));

            // 本を作成
            let _ = book.build_entries(&token, path.clone(), &base_dir);

            // ファイル名からインデックスを取得
            let file_name = file::file_name(&path);
            let volume = library.get_index_by_path(book.path());

            // ファイルが画像かどうかを判断
            let index = if file::is_image(&path) {
                book.get_index_by_filename(&file_name.to_string())
            } else {
                books_last_index.iter().find(|(p, _)| p == book.path()).map(|(_, p)| p).copied()
            };

            // ジョブ結果を作成
            let result = if let Err(_) = library_result {
                job::FileScanResult::Failed {
                    path,
                    error: "build library failed.".to_string(),
                }
            } else if book.is_empty() {
                job::FileScanResult::Failed {
                    path,
                    error: "book is empty".to_string(),
                }
            } else {
                job::FileScanResult::Found {
                    library,
                    volume,
                    book,
                    index,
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
    /// * `job` - ジョブ
    pub fn result(&self,
        state: &mut state::State,
        book_scan_job: &mut job::BookScanJob,
        archive_load_job: &mut job::ArchiveLoadJob,
        image_load_job: &mut job::ImageLoadJob,
    ) {
        // ジョブ結果を受信
        while let Ok((generation, result)) = self.result_rx.try_recv() {
            if generation != self.generation.load(Ordering::Relaxed) { continue; }

            // ジョブ結果を反映
            state.files.file_scan_result(
                &state.config,
                result,
                &mut state.archive_load_token,
                &mut state.image_load_token,
                book_scan_job,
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
