use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// 世代トークン
/// * `generation` - ジョブ実行時の世代
/// * `current` - 今のジョブ実行中の世代（BookScanJob と共通）
pub(crate) struct GenToken {
    pub generation: u64,
    pub current: Arc<AtomicU64>,
}
impl GenToken {
    /// キャンセルされたかどうか
    /// * `return` - キャンセルされたかどうか
    pub fn is_canceled(&self) -> bool {
        self.current.load(Ordering::Relaxed) != self.generation
    }
}
