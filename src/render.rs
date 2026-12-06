use crate::{state, config, error, lang, event, file, ui, model, update, job};
use crate::event::input;

/// 描画用のウィジェット
pub struct Render {
    /// アプリケーションの状態
    state: state::State,

    /// ジョブ
    job: state::Job,

    /// イベントアクション
    pending_actions: Vec<event::EventAction>,

    /// 本のモデル
    /// 最後に読んだページ用のモデルを追加
    book_model: model::Book,
}

/// public methods
impl Render {
    pub fn new(cc: &eframe::CreationContext<'_>, config: config::Config) -> Self {
        // フォントと SVG を追加
        ui::install(&cc.egui_ctx);

        // スタイルを設定
        cc.egui_ctx.global_style_mut(|style| {
            // ラベルを選択できないようにする
            style.interaction.selectable_labels = false;
        });

        // イベントコンテキストを設定
        event::launch::set_ctx(cc.egui_ctx.clone());

        // 前回保存した Config があれば復元（なければ引数の config を使う）
        let mut config = cc.storage
            .and_then(|storage| eframe::get_value(storage, eframe::APP_KEY))
            .unwrap_or(config);

        // 言語を設定
        lang::set(config.language());

        // 範囲外の値をクランプ
        config.clamp_values();

        // 本のモデルを作成
        let book_model = model::Book::new();

        // アプリケーションの状態を作成
        let state = state::State {
            config,
            files: file::OpenFiles::new(),
            setting_token: state::SettingToken::new(),
            update_token: update::UpdateToken::new(),
            error_token: state::ErrorToken::new(),
            load_token: job::LoadToken::new(),
        };

        // ジョブを作成
        let job = state::Job {
            file_scan_job: job::FileScanJob::new(cc.egui_ctx.clone()),
            book_scan_job: job::BookScanJob::new(cc.egui_ctx.clone()),
            image_load_job: job::ImageLoadJob::new(cc.egui_ctx.clone()),
            update_job: update::UpdateJob::new(cc.egui_ctx.clone()),
        };

        Self {
            state,
            job,
            pending_actions: Vec::new(),
            book_model,
        }
    }
}

/// eframe::App の実装
impl eframe::App for Render {
    /// 終了前に Config の状態を保存
    /// * `storage` - ストレージ
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.state.config);
    }

    /// 描画
    /// * `ui` - UI
    /// * `frame` - フレーム
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // ジョブ結果を取得
        self.job_results();

        // OS から渡されたファイルを処理
        self.open_from_os();

        // 画像読み込みジョブを実行
        self.load_images();

        // 入力イベントを処理
        self.input_events(ui);

        // イベントアクションを処理
        self.process_pending_actions(ui);

        // メインウィンドウを描画
        ui::draw(
            ui,
            &mut self.state,
            &mut self.pending_actions,
        );
    }
}

/// private methods
impl Render {
    fn load_images(&mut self) {
        // 現在のページを取得
        let pages = self.state.files.current_spread_index(None);
        if pages.is_empty() { return; }

        // 画像読み込みトークンをクリア
        self.state.load_token.clear_pending();

        // 現在のページを読み込む
        for page in pages {
            // ページが読み込み済みかどうか
            if self.state.files.is_page_loaded(page) { continue; }

            // 画像読み込みトークンに追加
            self.state.load_token.push(page);
        }

        // 先読み処理
        for i in 1..=*self.state.config.preloading() {
            // 前のページリストを取得
            let pages = self.state.files.current_spread_index(Some(i as isize));
            if pages.is_empty() { continue; }

            // 前のページを先読み
            for page in pages {
                if self.state.files.is_page_loaded(page) { continue; }
                self.state.load_token.push(page);
            }

            // 後のページリストを取得
            let pages = self.state.files.current_spread_index(Some(-(i as isize)));
            if pages.is_empty() { continue; }

            // 後のページを先読み
            for page in pages {
                if self.state.files.is_page_loaded(page) { continue; }
                self.state.load_token.push(page);
            }
        }

        // 画像読み込みジョブを実行
        self.job.image_load_job.run(
            *self.state.config.concurrent(),
            &mut self.state.files,
            &mut self.state.load_token,
        );
    }

    /// ジョブ結果を取得
    fn job_results(&mut self) {
        // 本のスキャンジョブ結果を取得
        self.job.file_scan_job.result(
            &mut self.state,
            &mut self.job.image_load_job,
        );

        // 本のスキャンジョブ結果を取得
        self.job.book_scan_job.result(
            &mut self.state,
            &mut self.job.image_load_job,
        );

        // 画像読み込みジョブ結果を取得
        self.job.image_load_job.result(
            &mut self.state.files,
            &mut self.state.load_token,
        );

        // 更新結果を取得
        self.job.update_job.result(&mut self.state.update_token);
    }

    /// OS の「このアプリで開く」やコマンドライン引数のファイルを処理
    fn open_from_os(&mut self) {
        let Some(path) = event::launch::take_path() else {
            return;
        };

        // ファイルを開く
        let result = event::open::launch(
            path,
            &mut self.book_model,
            &mut self.job.file_scan_job,
            *self.state.config.open_last_page(),
        );

        // ファイルを開く結果を処理
        self.open_result(result);
    }

    /// 入力イベントを処理
    /// * `ui` - UI
    fn input_events(&mut self, ui: &mut egui::Ui) {
        // ドラッグ&ドロップされたファイルを処理
        input::drop(ui, &mut self.pending_actions);

        // Command + O キーが押されたらファイルダイアログを開く
        input::command_open(ui, &mut self.pending_actions);

        // Command + Comma キーが押されたら設定ウィンドウを開く
        input::command_comma(ui, &mut self.pending_actions);

        // Command + W キーが押されたら開いている本を閉じる
        input::command_w(ui, &mut self.pending_actions);

        // キーイベントを処理
        input::arrow_left(ui, &mut self.pending_actions);
        input::arrow_right(ui, &mut self.pending_actions);
    }

    /// イベントアクションを処理
    /// * `ui` - UI
    fn process_pending_actions(&mut self, ui: &mut egui::Ui) {
        // イベントアクションがない場合は何もしない
        if self.pending_actions.is_empty() { return; }

        // エラーモーダルをリセット
        self.state.error_token.reset();

        // アクション処理後に最後に読んだページを保存するかどうか
        let mut is_save_page = false;

        // 処理予約されたアクションを取り出して空にする
        let mut pending_actions = std::mem::take(&mut self.pending_actions);

        // 取り出されたアクションを処理
        for action in pending_actions.drain(..) {
            match event::handle(ui.ctx(), &mut self.state, &mut self.job, &mut self.book_model, action) {
                Ok(event::ActionResult::None) => {},
                Ok(event::ActionResult::SaveLastPage) => {
                    is_save_page = true;
                }
                Ok(event::ActionResult::OpenFileSuccess) => {
                    self.open_result(Ok(true));
                }
                Err(e) => {
                    self.state.error_token.show(e);
                }
            }

            // 再描画を要求
            ui.ctx().request_repaint();
        }

        // 最後に読んだページを保存
        if is_save_page {
            self.save_last_page();
        }
    }

    /// ファイルを開く結果を処理
    /// * `result` - ファイルを開く結果
    fn open_result(&mut self, result: error::Result<bool>) {
        // エラーモーダルをリセット
        self.state.error_token.reset();

        // ファイルを開く結果を処理
        match result {
            Ok(true) => {
                // 最後に読んだページを保存
                self.save_last_page();

                // 画像読み込みトークンをクリア
                self.state.load_token.clear();

                // 画面に表示させるページリストを作成
                self.state.files.build_spreads(
                    *self.state.config.cover_layout(),
                    *self.state.config.page_layout()
                );
            }
            Ok(false) => {},
            Err(e) => self.state.error_token.show(e),
        }
    }

    /// sqlite に最後に読んだページを保存
    fn save_last_page(&mut self) {
        if !*self.state.config.remembered_last_page() {
            return;
        }

        let path = self.state.files.book_path();
        let page = self.state.files.current_page();
        if let Err(e) = self.book_model.save_last_page(&path, page) {
            self.state.error_token.show(e);
        }
    }
}
