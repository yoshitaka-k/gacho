use crate::{state, config, error, event, file};

/// メインパネルを表示する
/// * `ui` - UI
/// * `config` - 設定
/// * `files` - 開いているファイル
/// * `pending_actions` - 処理予約
/// * `error_token` - エラートークン
pub(crate) fn view(
    ui: &mut egui::Ui,
    config: &config::Config,
    files: &mut file::OpenFiles,
    pending_actions: &mut Vec<event::EventAction>,
    error_token: &mut state::ErrorToken,
) {
    egui::CentralPanel::default().show(ui, |ui| {
        // クリックエリアを作成
        let rect = ui.max_rect();
        let click = ui.interact(rect, ui.id().with("middle"), egui::Sense::click());

        // 本画像の available_size を先に取る
        let available_rect = ui.available_rect_before_wrap();
        let available = available_rect.size();

        // 現在のページの画像を取得
        match files.spread_images(None) {
            // 画像がある場合は画像を表示
            Ok(images) if !images.is_empty() => {
                image_viewer(
                    ui,
                    config,
                    &images,
                    error_token,
                );
            }
            // 画像がない場合は何もしない
            Ok(_) => (),
            // エラーが発生した場合はエラーを表示
            Err(e) => {
                error_token.show(e);
            }
        };

        // 前後の画像を先読み
        for i in 1..=*config.preloading() {
            // 前の画像を先読み
            if let Ok(images) = files.spread_images(Some(i as isize)) {
                for image_file in images {
                    if let Some(image) = ui_image(&image_file) {
                        let _ = image.load_for_size(ui.ctx(), available);
                    }
                }
            }

            // 後の画像を先読み
            if let Ok(images) = files.spread_images(Some(-(i as isize))) {
                for image_file in images {
                    if let Some(image) = ui_image(&image_file) {
                        let _ = image.load_for_size(ui.ctx(), available);
                    }
                }
            }
        }

        // クリックイベントを処理
        if click.clicked() {
            if let Some(pos) = click.interact_pointer_pos() {
                // クリックした位置の左右を判断
                let position = if pos.x < ui.max_rect().max.x / 2.0 {
                    event::EventAction::Left
                } else {
                    event::EventAction::Right
                };
                pending_actions.push(position);
            }
        }
    });
}

/// 画像を表示する
/// * `image_file` - 画像ファイル
/// * `return` - 画像
fn ui_image(image_file: &file::Image) -> Option<egui::Image<'static>> {
    // テクスチャがある場合はテクスチャを表示
    let image = if let Some(texture) = image_file.texture() {
        Some(egui::Image::new(texture))
    } else {
        None
    };

    image.map(|image| {
        image.maintain_aspect_ratio(true)
            .show_loading_spinner(false)
    })
}

/// 画像を読み込む
/// * `ui` - UI
/// * `image` - 画像
/// * `image_file` - 画像ファイル
/// * `display_size` - 表示サイズ
/// * `is_loading` - 読み込み中かどうか
/// * `error_token` - エラートークン
/// * `return` - 読み込み完了
fn image_load(
    ui: &mut egui::Ui,
    image: egui::Image<'_>,
    image_file: &file::Image,
    display_size: egui::Vec2,
    is_loading: bool,
    error_token: &mut state::ErrorToken,
) {
    match image.load_for_size(ui.ctx(), display_size) {
        // 読み込み完了
        Ok(egui::load::TexturePoll::Ready { .. }) => {
            ui.add(image);
        }
        // 読み込み中
        Ok(egui::load::TexturePoll::Pending { .. }) => {
            if is_loading {
                ui.spinner();
            }
        }
        // 読み込みエラー
        Err(e) => {
            let error = error::GachoError::file_error(e.to_string(), image_file.path().clone());
            error_token.show(error);
        }
    }
}

/// 画像を表示する
/// * `ui` - UI
/// * `config` - 設定
/// * `images` - 画像
/// * `error_token` - エラートークン
fn image_viewer(
    ui: &mut egui::Ui,
    config: &config::Config,
    images: &Vec<file::Image>,
    error_token: &mut state::ErrorToken,
) {
    // 本画像の available_size を先に取る
    let available_rect = ui.available_rect_before_wrap();
    let available = available_rect.size();

    // 画像のサイズを計算
    let n = images.len() as f32;
    let max_each = egui::vec2(available.x / n, available.y);
    let display_sizes: Vec<egui::Vec2> = images.iter().map(|image| {
        image.fit_to(max_each)
    }).collect();

    // 画像の総幅と総高を計算
    let total_width: f32 = display_sizes.iter().map(|size| size.x).sum();
    let total_height = display_sizes.iter().map(|size| size.y).fold(0.0_f32, f32::max);
    let rect = egui::Align2::CENTER_CENTER
        .align_size_within_rect(egui::vec2(total_width, total_height), available_rect);

    // 画像を表示
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.horizontal(|ui| {
            // 画像とサイズを組み合わせてベクターに格納
            let mut images: Vec<(&file::Image, egui::Vec2)> = images.iter().zip(display_sizes).collect();

            // 読み込み方向によって画像を反転
            if matches!(config.read_from(), config::ReadFrom::LeftToRight) {
                images.reverse();
            }

            // 画像を表示
            for (image_file, display_size) in images {
                if let Some(image) = ui_image(image_file).map(|image| {
                    image.fit_to_exact_size(display_size)
                }) {
                    image_load(ui, image, image_file, display_size, true, error_token);
                } else {
                    ui.spinner();
                }
            }
        });
    });
}
