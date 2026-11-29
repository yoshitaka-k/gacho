use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// スキャントークン
/// * `generation` - ジョブ実行時の世代
/// * `current` - 今のジョブ実行中の世代（BookScanJob と共通）
pub(crate) struct ScanToken {
    pub generation: u64,
    pub current: Arc<AtomicU64>,
}
impl ScanToken {
    /// キャンセルされたかどうか
    /// * `return` - キャンセルされたかどうか
    pub fn is_canceled(&self) -> bool {
        self.current.load(Ordering::Relaxed) != self.generation
    }
}
