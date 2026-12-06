use crate::{config, lang, ui};
use crate::ui::assets::svg;
use crate::ui::setting;

/// 前処理数を表示
/// * `config` - 設定
/// * `ui` - UI
pub(crate) fn view(
    ui: &mut egui::Ui,
    config: &mut config::Config
) {
    // メモリのラベルの幅を設定
    let memory_label_width = if lang::current().code == "en" {
        ui::MEMORY_EN_LABEL_WIDTH
    } else {
        ui::MEMORY_JA_LABEL_WIDTH
    };

    // グループヘッダーパネルを表示
    setting::header_panel(ui, svg::MEMORY, lang::current().setting_memory.memory);

    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.take_available_width();

        // 最後に読んだページを保存するかどうかを表示
        ui.horizontal(|ui| {
            ui::add_label(ui, lang::current().setting_memory.remembered_last_page, memory_label_width);
            ui.scope(|ui| {
                ui.radio_value(config.remembered_last_page_mut(), true, lang::current().setting_memory.yes);
                ui.radio_value(config.remembered_last_page_mut(), false, lang::current().setting_memory.no);
            });
        });

        // 最後に読んだページを開くかどうかを表示
        ui.add_enabled_ui(*config.remembered_last_page(), |ui| {
            ui.horizontal(|ui| {
                ui::add_label(ui, lang::current().setting_memory.open_last_page, memory_label_width);
                ui.scope(|ui| {
                    ui.radio_value(config.open_last_page_mut(), true, lang::current().setting_memory.yes);
                    ui.radio_value(config.open_last_page_mut(), false, lang::current().setting_memory.no);
                });
            });
        });

        // 最後に読んだページを開くかどうかを変更した場合は本を再読み込みする必要がある
        setting::warning_note(ui, lang::current().setting_memory.memory_warning);
    });
}
