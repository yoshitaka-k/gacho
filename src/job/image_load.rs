//! 画像を読んでサイズを GPU の上限に合わせてリサイズするジョブ

use std::path::Path;
use std::sync::{mpsc, Arc};
use std::sync::atomic::{AtomicU64, Ordering};
use std::panic::{catch_unwind, AssertUnwindSafe};
use crate::{config, job, file, error};

/// ジョブの世代の初期値
const GENERATION_INIT: u64 = 0;
/// ジョブの世代の加算数
const GENERATION_STEP: u64 = 1;

/// ジョブ実行中カウントの加算数
const RUNNING_COUNT_STEP: u64 = 1;

/// 画像のフィルター種類
const DEFAULT_FILTER: image::imageops::FilterType = image::imageops::FilterType::Triangle;

/// 画像読み込みジョブ
pub(crate) struct LoadJob {
    /// コンテキスト
    ctx: egui::Context,

    /// ジョブ結果を送信するチャネル
    result_tx: mpsc::Sender<(u64, job::ImageLoadResult)>,
    /// ジョブ結果を受信するチャネル
    result_rx: mpsc::Receiver<(u64, job::ImageLoadResult)>,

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

        // テクスチャ化されていない画像の候補を取得
        let indices = job::untextured_indices(config, files);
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

    /// ジョブを実行
    /// * `concurrent` - 並行処理数
    /// * `files` - ファイルのインスタンス
    /// * `load_token` - 画像読み込みトークン
    pub fn run(&mut self,
        concurrent: usize,
        files: &mut file::OpenFiles,
        load_token: &mut job::LoadToken,
    ) {
        // スキップするインデックスを格納するベクター
        let mut skipped_indexes: Vec<usize> = Vec::new();

        let max_size = self.ctx.input(|i| i.max_texture_side) as u32;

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

            // 画像のパスを取得
            let path = image.path().clone();

            // 画像のバイト列と寸法（幅・高さ）を取得
            let bytes = image.bytes().to_vec();
            let dimension = (image.dimension().x as u32, image.dimension().y as u32);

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
                // ジョブ中のパニックをキャッチ
                let result = catch_unwind(AssertUnwindSafe(|| {
                    // バイト列が空の場合はファイルから読み込む
                    let bytes = if bytes.is_empty() {
                        match std::fs::read(Path::new(&path)) {
                            Ok(bytes) => bytes,
                            Err(e) => return Err(error::GachoError::from_io(e, path))
                        }
                    } else {
                        bytes
                    };

                    // 画像をリサイズ
                    resize_image(bytes, dimension, max_size)
                }));

                // ジョブ中のパニックをキャッチした結果からジョブ結果を作成
                let result = match result {
                    Ok(Ok(color_image)) => job::ImageLoadResult::Found { index, color_image },
                    Ok(Err(e)) => job::ImageLoadResult::Failed { index, error: e.to_string() },
                    Err(_) => job::ImageLoadResult::Failed { index, error: "panic in resizing image".to_string() },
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
        ctx: &egui::Context,
        files: &mut file::OpenFiles,
        token: &mut job::LoadToken,
    ) {
        // ジョブ結果を受信
        while let Ok((generation, result)) = self.result_rx.try_recv() {
            // 世代が一致していない場合はスキップ
            if generation != self.generation.load(Ordering::Relaxed) { continue; }

            // アーカイブ内の画像の読み込みを反映
            files.image_load_result(ctx, result, token);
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

/// 画像のサイズを計算
/// * `image_size` - 画像のサイズ
/// * `max_size` - 最大サイズ
/// * `return` - リサイズ後のサイズ
fn calculate_size(image_size: (u32, u32), max_size: u32) -> (u32, u32) {
    let (image_width, image_height) = image_size;

    // 比率を計算
    let ratio = (max_size as f64 / image_width as f64).min(max_size as f64 / image_height as f64);

    // 幅と高さを計算
    let width = (image_width as f64 * ratio.min(1.0)).round().max(1.0) as u32;
    let height = (image_height as f64 * ratio.min(1.0)).round().max(1.0) as u32;

    (width, height)
}

/// リサイズ
/// * `image` - リサイズする画像
/// * `max_size` - 最大サイズ
/// * `return` - リサイズ後の画像
fn resize_image(
    bytes: Vec<u8>,
    dimension: (u32, u32),
    max_size: u32,
) -> error::Result<egui::ColorImage> {
    let (image_width, image_height) = dimension;

    // リサイズ後のサイズを配列に格納
    let mut dimention = [
        image_width as usize,
        image_height as usize,
    ];

    // 画像をデコード
    let dynamic_image = image::load_from_memory(&bytes).map_err(|e| {
        error::GachoError::image_error(e.to_string())
    })?;
    let mut rgba_image = dynamic_image.to_rgba8();

    // リサイズ後のサイズが最大サイズを超えている場合はリサイズ
    if (image_width > max_size) || (image_height > max_size) {
        // リサイズ後のサイズを計算
        let (width, height) = calculate_size((image_width, image_height), max_size);

        // 画像をリサイズ
        let resized_image = dynamic_image.resize_exact(width, height, DEFAULT_FILTER);

        // リサイズ後のサイズを設定とRGBA画像を更新
        dimention = [
            width as usize,
            height as usize,
        ];
        rgba_image = resized_image.to_rgba8();
    }

    // RGBA画像をピクセル配列に変換
    let pixels = rgba_image.as_flat_samples();

    // ピクセルをColorImageに変換
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        dimention,
        pixels.as_slice(),
    );

    Ok(color_image)
}
