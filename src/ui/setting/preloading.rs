use crate::{config, lang, ui};
use crate::ui::assets::svg;
use crate::ui::setting;

/// 前後の画像を読み込む数を表示
/// * `config` - 設定
/// * `ui` - UI
pub(crate) fn view(
    ui: &mut egui::Ui,
    config: &mut config::Config
) {
    // 前後の画像を読み込む数のラベルの幅を設定
    let preloading_label_width = if lang::current().code == "en" {
        ui::PRELOADING_EN_LABEL_WIDTH
    } else {
        ui::PRELOADING_JA_LABEL_WIDTH
    };

    // 並行処理数のラベルの幅を設定
    let concurrent_label_width = if lang::current().code == "en" {
        ui::CONCURRENT_EN_LABEL_WIDTH
    } else {
        ui::CONCURRENT_JA_LABEL_WIDTH
    };

    // グループヘッダーパネルを表示
    setting::header_panel(ui, svg::CACHED, lang::current().setting_preloading.preloading);

    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.take_available_width();

        // 前後の画像を読み込む数を表示
        ui.horizontal(|ui| {
            ui::add_label(ui, lang::current().setting_preloading.load_pages, preloading_label_width);
            ui.scope(|ui| {
                ui.spacing_mut().slider_width = setting::remaining_slider_width(ui);
                ui.add(egui::Slider::new(config.preloading_mut(), config::MIN_PRELOADING..=config::MAX_PRELOADING));
            });
        });
    });

    ui.add_space(ui::SETTING_ADD_SPACING);

    // グループヘッダーパネルを表示
    setting::header_panel(ui, svg::MEMORY, lang::current().setting_preloading.concurrent);

    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.take_available_width();

        // 並行処理数を表示
        ui.horizontal(|ui| {
            ui::add_label(ui, lang::current().setting_preloading.processing, concurrent_label_width);
            ui.scope(|ui| {
                ui.spacing_mut().slider_width = setting::remaining_slider_width(ui);
                ui.add(egui::Slider::new(config.concurrent_mut(), config::MIN_CONCURRENT..=config::MAX_CONCURRENT));
            });
        });
    });
}
