use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use getset::{Getters, Setters, MutGetters};
use crate::file;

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

/// 画像読み込みトークンに対象ページを追加
/// * `files` - ファイルのインスタンス
/// * `load_token` - 画像読み込みトークン
/// * `offset` - オフセット
pub(crate) fn push_unloaded_pages(
    files: &mut file::OpenFiles,
    load_token: &mut LoadToken,
    offset: Option<isize>
) {
    // ページリストを取得
    for page in files.current_spread_index(offset) {
        // ページが読み込み済みかどうか
        if files.is_page_loaded(page) { continue; }

        // 画像読み込みトークンに追加
        load_token.push(page);
    }
}
