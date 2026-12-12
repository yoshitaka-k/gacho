mod token;

pub(crate) use token::SettingToken;
pub(crate) use token::ErrorToken;

use crate::{config, file, lang, update, job};

/// アプリケーションの状態
pub(crate) struct State {
    pub config: config::Config,
    pub files: file::OpenFiles,
    pub setting_token: SettingToken,
    pub update_token: update::UpdateToken,
    pub error_token: ErrorToken,
    pub archive_load_token: job::LoadToken,
    pub image_load_token: job::LoadToken,
}

/// ジョブ
pub(crate) struct Job {
    pub file_scan_job: job::FileScanJob,
    pub book_scan_job: job::BookScanJob,
    pub archive_load_job: job::ArchiveLoadJob,
    pub image_load_job: job::ImageLoadJob,
    pub update_job: update::UpdateJob,
}

/// 設定タブ
#[derive(PartialEq)]
pub(crate) enum SettingTab {
    General,
    Layout,
    Memory,
    Preloading,
    About,
}
impl std::fmt::Display for SettingTab {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SettingTab::General => write!(f, "{}", lang::current().setting.general),
            SettingTab::Layout => write!(f, "{}", lang::current().setting.layout),
            SettingTab::Memory => write!(f, "{}", lang::current().setting.memory),
            SettingTab::Preloading => write!(f, "{}", lang::current().setting.preloading),
            SettingTab::About => write!(f, "{}", lang::current().setting.about),
        }
    }
}
