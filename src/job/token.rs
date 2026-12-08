use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use getset::{Getters, Setters, MutGetters};
use crate::{config, file};

/// 世代トークン
pub(crate) struct GenToken {
    /// ジョブ実行時の世代
    pub generation: u64,
    /// 今のジョブ実行中の世代（BookScanJob と共通）
    pub current: Arc<AtomicU64>,
}
impl GenToken {
    /// キャンセルされたかどうか
    /// * `return` - キャンセルされたかどうか
    pub fn is_canceled(&self) -> bool {
        self.current.load(Ordering::Relaxed) != self.generation
    }
}

/// 画像読み込みアイテム
/// * `index` - インデックス
/// * `running` - 実行中かどうか
#[derive(Debug, Clone, Getters, Setters)]
#[getset(get = "pub")]
pub(crate) struct LoadItem {
    index: usize,

    #[getset(set = "pub")]
    running: bool,
}
impl LoadItem {
    /// 新しい LoadItem を作成
    /// * `index` - インデックス
    pub fn new(index: usize) -> Self {
        Self { index, running: false }
    }

    /// 実行中かどうか
    /// * `return` - 実行中かどうか
    pub fn is_running(&self) -> bool {
        self.running
    }
}

/// 画像読み込みトークン
/// * `items` - LoadItem のリスト
#[derive(MutGetters)]
#[getset(get_mut = "pub")]
pub(crate) struct LoadToken {
    items: Vec<LoadItem>,
}
impl LoadToken {
    /// 新しい LoadToken を作成
    pub fn new() -> Self {
        Self { items: vec![] }
    }

    /// LoadItem をクリア
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// 実行していない LoadItem を削除
    pub fn clear_pending(&mut self) {
        self.items.retain(|item| item.is_running());
    }

    /// 新しい LoadItem を追加
    /// * `index` - 追加するインデックス
    pub fn push(&mut self, index: usize) {
        // すでに追加されている場合は処理を終了
        if self.items.iter().any(|item| *item.index() == index) { return; }

        // 新しい LoadItem を追加
        self.items.push(LoadItem::new(index));
    }

    /// 指定したインデックスの LoadItem を削除
    /// * `index` - 削除するインデックス
    pub fn remove(&mut self, index: usize) {
        self.items.retain(|item| *item.index() != index);
    }
}

/// 読み込み済みページのインデックスを取得
/// * `config` - 設定
/// * `files` - ファイルのインスタンス
/// * `return` - 読み込み済みページのインデックス
pub(crate) fn keep_indices(
    config: &config::Config,
    files: &mut file::OpenFiles,
) -> Vec<usize> {
    let mut indices = Vec::new();

    // 先読みページから読み込み済みページを取得
    for index in preload_indices(config, files) {
        if !files.is_index_loaded(index) { continue; }

        indices.push(index);
    }

    indices
}

/// 未読み込みページのインデックスを取得
/// * `config` - 設定
/// * `files` - ファイルのインスタンス
/// * `return` - 未読み込みページのインデックス
pub(crate) fn unloaded_indices(
    config: &config::Config,
    files: &mut file::OpenFiles,
) -> Vec<usize> {
    let mut indices = Vec::new();

    // 先読みページから未読み込みページを取得
    for index in preload_indices(config, files) {
        if files.is_index_loaded(index) { continue; }

        indices.push(index);
    }

    indices
}

/// 先読みするページのインデックスを取得
/// * `config` - 設定
/// * `files` - ファイルのインスタンス
/// * `return` - 先読みするページのインデックス
fn preload_indices(
    config: &config::Config,
    files: &mut file::OpenFiles,
) -> Vec<usize> {
    let mut indices = Vec::new();

    // 現在のページを先読み
    for index in files.current_spread_index(None) {
        // 画像読み込みトークンに追加
        indices.push(index);
    }

    // 先読みするページ数を取得
    for i in 1..=*config.preloading() {
        // 前のページを先読み
        for index in files.current_spread_index(Some(i as isize)) {
            indices.push(index);
        }

        // 後のページを先読み
        for index in files.current_spread_index(Some(-(i as isize))) {
            indices.push(index);
        }
    }

    indices
}
