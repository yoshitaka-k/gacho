use std::path::{Path, PathBuf};
use getset::{Getters, MutGetters, Setters};

use crate::{config, file, error, job};

/// ページのデフォルトのインデックス
const DEFAULT_INDEX: usize = 0;

/// 画面に表示するページの種類
#[derive(Clone, Copy)]
pub enum Spread {
    /// 単一ページ
    Single { index: usize },
    /// 見開きページ
    Pair { left: usize, right: usize },
}

/// ドロップされたファイルを管理する構造体
#[derive(Getters, MutGetters, Setters)]
pub struct OpenFiles {
    /// 本の構造体
    ///
    /// 開いている本の情報を管理する
    ///
    #[getset(get = "pub", get_mut = "pub")]
    book: file::Book,

    /// 選択されたファイルのインデックス
    #[getset(get = "pub", set = "pub")]
    index: Option<usize>,

    /// 画面に表示させるページリスト
    spreads: Vec<Spread>,

    /// 画面に表示させるページリストのインデックス
    #[getset(get_mut = "pub")]
    current_spread: Option<usize>,

    /// ライブラリの構造体
    ///
    /// cbz (zip) ファイルだったら同階層の cbz (zip) ファイルをライブラリに追加
    ///
    library: file::Library,

    /// ライブラリのインデックス
    volume: Option<usize>,
}

/// public methods
impl OpenFiles {
    /// 新しい OpenFiles を作成
    /// * `return` - OpenFiles のインスタンス
    pub fn new() -> Self {
        Self {
            book: file::Book::new(),
            index: None,
            spreads: vec![],
            current_spread: None,
            library: file::Library::new(),
            volume: None,
        }
    }

    /// ファイルをクリア
    pub fn clear(&mut self) {
        self.book.clear();
        self.index = None;
        self.spreads.clear();
        self.current_spread = None;
        self.library.clear();
        self.volume = None;
    }

    /// 本の名前を取得
    /// * `return` - 本の名前
    pub fn book_title(&self) -> &str {
        &self.book.title()
    }

    /// 本のパスを取得
    /// * `return` - 本のパス
    pub fn book_path(&self) -> &Path {
        self.book.path()
    }

    /// 本のページ数を取得
    /// * `return` - 本のページ数
    pub fn book_len(&self) -> usize {
        self.book.len()
    }

    /// 本が空かどうか
    /// * `return` - 本が空かどうか
    pub fn book_is_empty(&self) -> bool {
        self.book.is_empty()
    }

    /// 本の画像を取得
    /// * `return` - 本の画像
    pub fn book_images(&self) -> &Vec<file::Image> {
        self.book.images()
    }

    /// 本の画像のIDを取得
    /// * `return` - 本の画像の ID ベクター
    pub fn book_image_ids(&self) -> Vec<u64> {
        self.book.image_ids()
    }

    /// 本の画像を取得
    /// * `index` - インデックス
    /// * `return` - 本の画像
    pub fn book_image_by_index(&self, index: usize) -> Option<&file::Image> {
        self.book.get_image_by_index(index)
    }

    /// 本のインデックスを取得
    /// * `return` - 本のインデックス
    pub fn current_index(&self) -> usize {
        self.index.unwrap_or(DEFAULT_INDEX)
    }

    /// ページリストの長さを取得
    /// * `return` - ページリストの長さ
    pub fn spreads_len(&self) -> usize {
        self.spreads.len()
    }

    /// 現在のページの状態を取得
    /// * `return` - 現在のインデックスの状態（前後にインデックスがあるかどうか）
    pub fn is_current_indices(&self) -> (bool, bool) {
        (self.is_first_index(), self.is_last_index())
    }

    /// 現在の本の状態を取得
    /// * `return` - 現在の本の状態（前後に本があるかどうか）
    pub fn is_current_books(&self) -> (bool, bool) {
        (self.is_prev_book(), self.is_next_book())
    }

    /// ページが読み込み済みかどうか
    /// * `index` - インデックス
    /// * `return` - ページが読み込み済みかどうか
    pub fn is_index_loaded(&self, index: usize) -> bool {
        let image = self.book.get_image_by_index(index);
        let Some(image) = image else { return false; };
        // アーカイブでない、またはバイト列が空でない場合は読み込み済み
        !image.is_archive() || !image.is_empty_bytes()
    }

    /// ページがテクスチャ化されているかどうか
    /// * `index` - インデックス
    /// * `return` - ページがテクスチャ化されているかどうか
    pub fn is_index_textured(&self, index: usize) -> bool {
        let image = self.book.get_image_by_index(index);
        let Some(image) = image else { return false; };

        // テクスチャ化されていて、バイト列が空でない場合はテクスチャ化されている
        image.texture().is_some() && !image.is_empty_bytes()
    }

    /// ページがアーカイブ内のページかどうか
    /// * `index` - インデックス
    /// * `return` - ページがアーカイブ内のページかどうか
    pub fn is_index_archived(&self, index: usize) -> bool {
        let image = self.book.get_image_by_index(index);
        let Some(image) = image else { return false; };
        image.is_archive() && image.is_empty_bytes()
    }

    /// 現在のページリストのインデックスを設定
    /// * `index` - 現在のページリストのインデックス
    pub fn set_current_spread(&mut self, index: usize) {
        self.current_spread = Some(index);

        // ページを更新
        self.update_index();
    }

    /// 読み込み済みのページを取得
    /// * `return` - 読み込み済みのページ
    pub fn preloaded_indices(&self) -> Vec<usize> {
        let mut indices = Vec::new();
        for index in self.spreads.iter() {
            match index {
                Spread::Single { index } => if self.is_index_loaded(*index) { indices.push(*index); }
                Spread::Pair { left, right } => {
                    if self.is_index_loaded(*left) { indices.push(*left); }
                    if self.is_index_loaded(*right) { indices.push(*right); }
                }
            }
        }
        indices
    }

    /// 現在のページを取得
    /// * `offset` - オフセット
    /// * `return` - 現在のページ
    pub fn current_spread_index(&mut self, offset: Option<isize>) -> Vec<usize> {
        // 表示するページのコマ番号を計算する
        let Some(index) = self.calc_current_index(offset) else {
            return vec![];
        };

        // 表示するページの情報を取得
        let result = self.spreads.get(index).copied().ok_or_else(|| {
            error::GachoError::index_error(index)
        });

        // 表示するページの情報を返す
        match result {
            Ok(Spread::Single { index }) => vec![index],
            Ok(Spread::Pair { left, right }) => vec![right, left],
            Err(e) => {
                log::error!("Failed to get current spread index: {}", e);
                vec![]
            }
        }
    }

    /// 現在の本を取得
    /// * `return` - 現在の本
    pub fn current_library_path(&self) -> Option<&PathBuf> {
        let Some(index) = self.volume else { return None; };
        self.library.get(index)
    }

    /// ページを忘れる
    /// * `index` - インデックス
    pub fn forget_image_by_index(&mut self, index: usize) {
        let Some(image) = self.book.get_image_by_index_mut(index) else { return; };
        image.clear_bytes();
    }

    /// 画面に表示させるページリストを作成
    /// * `cover_layout` - 表紙表示方式
    /// * `page_layout` - ページ送り表示方式
    pub fn build_spreads(&mut self,
        cover_layout: config::CoverLayout,
        page_layout: config::PageLayout,
    ) {
        self.spreads.clear();
        let mut index = 0;

        // 表紙（0ページ目）を単独表示
        if !self.book.is_empty() && matches!(cover_layout, config::CoverLayout::Single) {
            self.spreads.push(Spread::Single { index: 0 });
            index += 1;
        }

        while index < self.book.len() {
            let image = self.book.get_image_by_index(index);
            let Some(image) = image else {
                index += 1;
                continue;
            };

            // 単一ページで表示
            if matches!(page_layout, config::PageLayout::Single) {
                self.spreads.push(Spread::Single { index: index });
                index += 1;
                continue;
            }

            // 横長の場合は単一ページで表示
            if image.is_landscape() {
                self.spreads.push(Spread::Single { index: index });
                index += 1;
                continue;
            }

            // 次のページが存在して、次の画像も縦長であれば見開きページで表示
            if let Some(next_image) = self.book.get_image_by_index(index + 1) {
                if !next_image.is_landscape() {
                    // デフォルト Right to Left で表示
                    // Left to Right で表示する場合は Render 側で反転させる
                    let (left, right) = (index + 1, index);

                    self.spreads.push(Spread::Pair { left, right });
                    index += 2;
                    continue;
                }
            }

            // 次の画像がない、または次の画像が横長の場合は単一ページで表示
            self.spreads.push(Spread::Single { index: index });
            index += 1;
        }

        // ページインデックスから現在のページリストのインデックスを取得
        self.current_spread = if self.spreads.is_empty() {
            None
        } else {
            Some(
                self.index.and_then(|index| self.current_by_index(index))
                    .unwrap_or(DEFAULT_INDEX)
            )
        };

        // ページを更新
        self.update_index();
    }

    /// 選択されたページリストの画像のパスを取得
    /// * `offset` - オフセット
    /// * `return` - 選択された Image ベクター
    pub fn spread_images(&mut self, offset: Option<isize>) -> error::Result<Vec<file::Image>> {
        // 現在のページリストのインデックスを取得
        let Some(current_index) = self.calc_current_index(offset) else {
            return Ok(vec![]);
        };

        // ページリストを取得
        let mut images = vec![];
        match self.spreads.get(current_index).copied().ok_or_else(|| {
            error::GachoError::index_error(current_index)
        })? {
            Spread::Single { index } => {
                let image = self.book.ensure_image_by_index(index)?;
                if let Some(image) = image {
                    images.push(image);
                }
            }
            Spread::Pair { left, right } => {
                // デフォルト Right to Left で表示
                // Left to Right で表示する場合は Render 側で反転させる
                let image = self.book.ensure_image_by_index(left)?;
                if let Some(image) = image {
                    images.push(image);
                }
                let image = self.book.ensure_image_by_index(right)?;
                if let Some(image) = image {
                    images.push(image);
                }
            }
        }

        Ok(images)
    }

    /// 左へのインデックス
    ///
    /// 読み込み方向によって前後が変わる
    ///
    /// * `config` - 設定
    /// * `return` - 左へのインデックス、前後のライブラリを読み込んだかどうか
    pub fn left_page(&mut self,
        config: &config::Config
    ) -> error::Result<(Option<usize>, bool)> {
        let (index, library) = match config.read_from() {
            config::ReadFrom::RightToLeft => {
                 self.next_index()
            }
            config::ReadFrom::LeftToRight => {
                self.prev_index()
            }
        }?;

        Ok((index, library))
    }

    /// 右へのインデックス
    ///
    /// 読み込み方向によって前後が変わる
    ///
    /// * `config` - 設定
    /// * `return` - 右へのインデックス、前後のライブラリを読み込んだかどうか
    pub fn right_page(&mut self,
        config: &config::Config
    ) -> error::Result<(Option<usize>, bool)> {
        let (index, library) = match config.read_from() {
            config::ReadFrom::RightToLeft => {
                self.prev_index()
            }
            config::ReadFrom::LeftToRight => {
                self.next_index()
            }
        }?;

        Ok((index, library))
    }

    /// 左端のページへのインデックス
    ///
    /// 読み込み方向によって前後が変わる
    ///
    /// * `config` - 設定
    /// * `return` - 左端のページへのインデックス、前後のライブラリを読み込んだかどうか
    pub fn leftmost_page(&mut self,
        config: &config::Config
    ) -> error::Result<(Option<usize>, bool)> {
        let (index, library) = match config.read_from() {
            config::ReadFrom::RightToLeft => {
                self.last_index()
            }
            config::ReadFrom::LeftToRight => {
                self.first_index()
            }
        }?;

        Ok((index, library))
    }

    /// 右端のページへのインデックス
    ///
    /// 読み込み方向によって前後が変わる
    ///
    /// * `config` - 設定
    /// * `return` - 右端のページへのインデックス、前後のライブラリを読み込んだかどうか
    pub fn rightmost_page(&mut self,
        config: &config::Config
    ) -> error::Result<(Option<usize>, bool)> {
        let (index, library) = match config.read_from() {
            config::ReadFrom::RightToLeft => {
                self.first_index()
            }
            config::ReadFrom::LeftToRight => {
                self.last_index()
            }
        }?;

        Ok((index, library))
    }

    /// スキャン結果を取得
    /// * `config` - 設定
    /// * `result` - スキャン結果
    /// * `archive_load_token` - アーカイブ読み込みトークン
    /// * `archive_load_job` - アーカイブ読み込みジョブ
    pub fn file_scan_result(&mut self,
        config: &config::Config,
        result: job::FileScanResult,
        archive_load_token: &mut job::LoadToken,
        image_load_token: &mut job::LoadToken,
        book_scan_job: &mut job::BookScanJob,
        archive_load_job: &mut job::ArchiveLoadJob,
        image_load_job: &mut job::ImageLoadJob,
    ) {
        match result {
            job::FileScanResult::Found { library, volume, book, index } => {
                // 本読み込みジョブを停止
                book_scan_job.stop_running();

                // 画像読み込みジョブを停止
                archive_load_job.stop_running();

                // 画像読み込みジョブを停止
                image_load_job.stop_running();

                // コンテキストの画像を忘れる
                archive_load_job.forget_all(self);

                // アーカイブ読み込みトークンをクリア
                archive_load_token.clear();

                // 画像読み込みトークンをクリア
                image_load_token.clear();

                // 結果を反映
                self.library = library;
                self.volume = volume;
                self.book = book;
                self.index = index;
                self.build_spreads(*config.cover_layout(), *config.page_layout());
            }
            job::FileScanResult::Failed { path, error } => {
                log::error!("Failed: {} {}", path.display(), error);
            }
        }
    }

    /// スキャン結果を取得
    /// * `config` - 設定
    /// * `result` - スキャン結果
    /// * `archive_load_token` - アーカイブ読み込みトークン
    /// * `archive_load_job` - アーカイブ読み込みジョブ
    pub fn book_scan_result(&mut self,
        config: &config::Config,
        result: job::BookScanResult,
        archive_load_token: &mut job::LoadToken,
        archive_load_job: &mut job::ArchiveLoadJob,
        image_load_job: &mut job::ImageLoadJob,
    ) {
        match result {
            job::BookScanResult::Found { book, index } => {
                // 画像読み込みジョブを停止
                archive_load_job.stop_running();

                // 画像読み込みジョブを停止
                image_load_job.stop_running();

                // コンテキストの画像を忘れる
                archive_load_job.forget_all(self);

                // 画像読み込みトークンをクリア
                archive_load_token.clear();

                // 結果を反映
                self.book = book;
                self.index = index;
                self.build_spreads(*config.cover_layout(), *config.page_layout());
            }
            job::BookScanResult::Failed { path, error } => {
                log::error!("BookScan Failed: {} {}", path.display(), error);
            }
        }
    }

    /// 画像読み込み結果を取得
    /// * `result` - 画像読み込み結果
    /// * `archive_load_token` - アーカイブ読み込みトークン
    pub fn archive_load_result(&mut self,
        result: job::ArchiveLoadResult,
        archive_load_token: &mut job::LoadToken,
    ) {
        match result {
            job::ArchiveLoadResult::Found { index, bytes } => {
                // トークンから LoadItem を削除
                archive_load_token.remove(index);

                let _ = self.book.set_image_bytes(index, bytes);
            }
            job::ArchiveLoadResult::Failed { index, error } => {
                // トークンから LoadItem を削除
                archive_load_token.remove(index);

                log::error!("ArchiveLoad Failed: {} {}", index, error);
            }
        }
    }

    /// 画像読み込み結果を取得
    /// * `result` - 画像読み込み結果
    /// * `image_load_token` - 画像読み込みトークン
    pub fn image_load_result(&mut self,
        ctx: &egui::Context,
        result: job::ImageLoadResult,
        image_load_token: &mut job::LoadToken,
    ) {
        match result {
            job::ImageLoadResult::Found { index, color_image } => {
                // トークンから LoadItem を削除
                image_load_token.remove(index);

                let _ = self.book.set_image_texture(ctx, index, color_image);
            }
            job::ImageLoadResult::Failed { index, error } => {
                // トークンから LoadItem を削除
                image_load_token.remove(index);

                log::error!("ImageLoad Failed: {}, index: {}", error, index);
            }
        }
    }
}

/// private methods
impl OpenFiles {
    /// 最初のインデックスかどうか
    /// * `return` - 最初のインデックスかどうか
    fn is_first_index(&self) -> bool {
        let Some(index) = self.current_spread else { return false; };
        index == 0
    }

    /// 最後のインデックスかどうか
    /// * `return` - 最後のインデックスかどうか
    fn is_last_index(&self) -> bool {
        let Some(index) = self.current_spread else { return false; };
        index >= self.spreads.len().saturating_sub(1)
    }

    /// 前に本があるかどうか
    /// * `return` - 前に本があるかどうか
    fn is_prev_book(&self) -> bool {
        let Some(index) = self.volume else { return false; };
        index > 0
    }

    /// 次に本があるかどうか
    /// * `return` - 次に本があるかどうか
    fn is_next_book(&self) -> bool {
        let Some(index) = self.volume else { return false; };
        index < self.library.len().saturating_sub(1)
    }

    /// 現在のボリュームが有効かどうか
    /// * `return` - 結果
    fn is_current_volume_valid(&self) -> bool {
        let Some(index) = self.volume else { return false; };
        let Some(_entry) = self.library.get(index) else { return false; };
        true
    }

    /// ページから現在のページリストのインデックスを取得
    /// * `page` - ページ
    /// * `return` - 現在のページリストのインデックス
    fn current_by_index(&self, index: usize) -> Option<usize> {
        self.spreads.iter().position(|spread| {
            match spread {
                Spread::Single { index: spread_index } => *spread_index == index,
                Spread::Pair { left, right } => *left == index || *right == index,
            }
        })
    }

    /// 表示する（表示予定のも）のページのコマ番号（インデックス）を計算
    /// * `offset` - オフセット
    /// * `return` - 表示する（表示予定のも）ページのインデックス
    fn calc_current_index(&self, offset: Option<isize>) -> Option<usize> {
        // 現在のページリストのインデックスを取得
        let Some(mut current_index) = self.current_spread else {
            return None;
        };

        // オフセットがある場合は現在のページリストのインデックスを更新
        if let Some(offset) = offset {
            if offset > 0 {
                let Some(add_index) = current_index.checked_add(offset.unsigned_abs()) else {
                    return None;
                };
                current_index = add_index;
            } else {
                let Some(sub_index) = current_index.checked_sub(offset.unsigned_abs()) else {
                    return None;
                };
                current_index = sub_index;
            }
        }

        // インデックスが範囲外の場合は None を返す
        if current_index >= self.spreads.len() { return None; }

        Some(current_index)
    }

    /// 次のページを取得
    /// * `return` - 次のインデックス、次のライブラリを読み込んだかどうか
    fn next_index(&mut self) -> error::Result<(Option<usize>, bool)> {
        if self.is_last_index() {
            // 次のライブラリを読み込む
            if self.move_next_library() {
                return Ok((self.index, true));
            }
        } else {
            if self.index_add() {
                self.update_index();
            }
        }

        Ok((self.index, false))
    }

    /// 前のページを取得
    /// * `return` - 前のインデックス、前のライブラリを読み込んだかどうか
    fn prev_index(&mut self) -> error::Result<(Option<usize>, bool)> {
        if self.is_first_index() {
            // 前のライブラリを読み込む
            if self.move_prev_library() {
                return Ok((self.index, true));
            }
        } else {
            if self.index_subtract() {
                self.update_index();
            }
        }

        Ok((self.index, false))
    }

    /// 最後のページを取得
    /// * `return` - 最後のインデックス、次のライブラリを読み込んだかどうか
    fn last_index(&mut self) -> error::Result<(Option<usize>, bool)> {
        if self.is_last_index() {
            // 次のライブラリを読み込む
            if self.move_next_library() {
                return Ok((self.index, true));
            }
        } else {
            self.current_spread = Some(self.spreads.len() - 1);
            self.update_index();
        }

        Ok((self.index, false))
    }

    /// 最初のページを取得
    /// * `return` - 最初のインデックス
    fn first_index(&mut self) -> error::Result<(Option<usize>, bool)> {
        if self.is_first_index() {
            // 前のライブラリを読み込む
            if self.move_prev_library() {
                return Ok((self.index, true));
            }
        } else {
            self.current_spread = Some(0);
            self.update_index();
        }

        Ok((self.index, false))
    }

    /// ページを更新
    /// * `from` - 読み込み方向
    fn update_index(&mut self) {
        if !self.spreads.is_empty() {
            let Some(index) = self.current_spread else { return; };
            let Some(spread) = self.spreads.get(index) else { return; };

            self.index = Some(match spread {
                Spread::Single { index } => *index,
                Spread::Pair { right, .. } => *right,
            });
        }
    }

    /// Library の volume を進める
    /// * `return` - volume を進められたかどうか
    fn move_next_library(&mut self) -> bool {
        if self.library.len() == 0 { return false; }
        let Some(index) = self.volume  else { return false; };

        if index == self.library.len() - 1 { return false; }

        // ボリュームを増やす
        self.volume_add();

        // 本が有効かどうか
        if self.is_current_volume_valid() {
            return true;
        } else {
            // 本が有効でない場合はボリュームを減らす
            self.volume_subtract();
            return false;
        }
    }

    /// Library の volume を戻す
    /// * `return` - volume を戻すことができたかどうか
    fn move_prev_library(&mut self) -> bool {
        if self.library.len() == 0 { return false; }
        let Some(index) = self.volume  else { return false; };

        if index == 0 { return false; }

        // ボリュームを減らす
        self.volume_subtract();

        // 本が有効かどうか
        if self.is_current_volume_valid() {
            return true;
        } else {
            // 本が有効でない場合はボリュームを増やす
            self.volume_add();
            return false;
        }
    }

    /// 次のファイルを取得
    /// * `offset` - オフセット
    fn index_add(&mut self) -> bool {
        if let Some(index) = self.current_spread {
            if index < self.spreads.len() - 1 {
                self.current_spread = Some(index + 1);
            } else {
                self.current_spread = Some(self.spreads.len() - 1);
            }

            return true;
        }

        return false;
    }

    /// 前のファイルを取得
    /// * `offset` - オフセット
    fn index_subtract(&mut self) -> bool {
        if let Some(index) = self.current_spread {
            if index as isize > 0 {
                self.current_spread = Some(index - 1);
            } else {
                self.current_spread = Some(0);
            }

            return true;
        }

        return false;
    }

    /// 次のボリュームを取得
    fn volume_add(&mut self) {
        if let Some(index) = self.volume {
            if index + 1 < self.library.len() {
                self.volume = Some(index + 1);
            } else {
                self.volume = Some(self.library.len() - 1);
            }
        }
    }

    /// 前のボリュームを取得
    fn volume_subtract(&mut self) {
        if let Some(index) = self.volume {
            if index > 0 {
                self.volume = Some(index - 1);
            } else {
                self.volume = Some(0);
            }
        }
    }
}
