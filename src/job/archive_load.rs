//! アーカイブ内の画像バイト列を取得するジョブ

use std::sync::{mpsc, Arc};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::panic::{catch_unwind, AssertUnwindSafe};
use crate::{config, job, file};

/// ジョブの世代の初期値
const GENERATION_INIT: u64 = 0;
/// ジョブの世代の加算数
const GENERATION_STEP: u64 = 1;

/// ジョブ実行中カウントの加算数
const RUNNING_COUNT_STEP: u64 = 1;

/// 画像読み込みジョブ
pub(crate) struct LoadJob {
    /// コンテキスト
    ctx: egui::Context,

    /// ジョブ結果を送信するチャネル
    result_tx: mpsc::Sender<(u64, job::ArchiveLoadResult)>,
    /// ジョブ結果を受信するチャネル
    result_rx: mpsc::Receiver<(u64, job::ArchiveLoadResult)>,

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

    /// 画像読み込みジョブを実行するための要求を準備
    /// * `config` - 設定
    /// * `files` - ファイルのインスタンス
    /// * `load_token` - 画像読み込みトークン
    pub fn request(&mut self,
        config: &config::Config,
        files: &mut file::OpenFiles,
        load_token: &mut job::LoadToken,
    ) {
        // 画像読み込みトークンをクリア
        load_token.clear_pending();

        // 先読みする画像の候補を取得
        let indices = job::unloaded_indices(config, files);
        for index in indices {
            load_token.push(index);
        }

        // 画像読み込みジョブを実行
        self.run(
            *config.concurrent(),
            files,
            load_token,
        );
    }

    /// 画像を忘れる
    /// * `config` - 設定
    /// * `files` - ファイルのインスタンス
    pub fn forget(&self,
        config: &config::Config,
        files: &mut file::OpenFiles,
    ) {
        let mut forget_indices: HashSet<usize> = HashSet::new();

        // 忘れる画像の候補を取得
        let loaded_indices = files.preloaded_indices()
            .into_iter()
            .collect::<HashSet<usize>>();

        // 残す画像の候補を取得
        let keep_indices = job::keep_indices(config, files)
            .into_iter()
            .collect::<HashSet<usize>>();

        // 忘れる画像から残す画像候補を省く
        forget_indices.extend(loaded_indices.difference(&keep_indices));

        // 忘れるページを処理
        for index in forget_indices {
            let Some(image) = files.book_image_by_index(index) else {
                continue;
            };

            // egui の画像を忘れる
            self.ctx.forget_image(&image.uri());

            // ファイルのバイト列を忘れる
            files.forget_image_by_index(index);
        }
    }

    /// コンテキストの画像を忘れる
    pub fn forget_all(&self, files: &file::OpenFiles) {
        for image in files.book_images() {
            self.ctx.forget_image(&image.uri());
        }
    }

    /// ジョブを実行
    /// * `concurrent` - 並行処理数
    /// * `files` - ファイルのインスタンス
    /// * `load_token` - 画像読み込みトークン
    pub fn run(&mut self,
        concurrent: usize,
        files: &mut file::OpenFiles,
        load_token: &mut job::LoadToken,
    ) {
        let mut skipped_indexes: Vec<usize> = Vec::new();

        // 画像読み込みタスクを処理
        for item in load_token.items_mut() {
            // タスクが実行済みの場合はスキップ
            if item.is_running() { continue; }

            // 処理するインデックスを取得
            let index = *item.index();

            // 本のファイル数がインデックスより小さい場合はスキップ
            if files.book_len() <= index {
                skipped_indexes.push(index);
                continue;
            }

            // 実行カウントが並行処理数を超えている場合はスキップ
            if !self.can_spawn(concurrent) {
                skipped_indexes.push(index);
                continue;
            }

            // 本の画像を取得
            let book = files.book();
            let Some(image) = book.get_image_by_index(index) else {
                skipped_indexes.push(index);
                continue;
            };

            // アーカイブでない場合はスキップ
            if !image.is_archive() || !image.is_empty_bytes() {
                skipped_indexes.push(index);
                continue;
            }

            // file::Archive を取得
            let Some(archive) = book.archive() else {
                log::error!("archive not found. index: {}", index);
                skipped_indexes.push(index);
                continue;
            };

            // 画像のアーカイブインデックスを取得
            let archive_index = *image.archive_index();

            // file::Archive をクローン
            let mut archive = archive.clone();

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
                    // ファイルのバイト列を取得
                    archive.get_bytes(archive_index)
                }));

                let result = match result {
                    // ファイルのバイト列を取得
                    Ok(Ok(bytes)) => job::ArchiveLoadResult::Found { index, bytes },
                    // get_bytes() 失敗
                    Ok(Err(e)) => job::ArchiveLoadResult::Failed { index, error: e.to_string() },
                    // クロージャ内でパニック
                    Err(_) => job::ArchiveLoadResult::Failed { index, error: "panic error.".to_string() },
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

        // スキップされたインデックスからタスクを削除
        for index in skipped_indexes {
            load_token.remove(index);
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

            // アーカイブ内の画像の読み込みを反映
            files.archive_load_result(result, token);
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
    /// ジョブ実行中カウントが並行処理数を超えているかどうか
    /// * `concurrent` - 並行処理数
    /// * `return` - 並行処理数内かどうか
    fn can_spawn(&self, concurrent: usize) -> bool {
        self.running_count.load(Ordering::Relaxed) < concurrent as u64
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
