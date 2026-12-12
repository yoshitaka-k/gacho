use std::path::{Path, PathBuf};
use getset::{Getters, MutGetters, Setters};

use crate::{file, error, job};

/// 本の情報
#[derive(Getters, MutGetters, Setters)]
#[getset(get = "pub")]
pub struct Book {
    /// ファイル一覧
    images: Vec<file::Image>,

    /// アーカイブ
    archive: Option<file::Archive>,

    /// 本の名前
    #[getset(set = "pub")]
    title: String,

    /// パス
    path: PathBuf,
}

/// public methods
impl Book {
    /// 新しい Book を作成
    /// * `return` - Book のインスタンス
    pub fn new() -> Self {
        Self {
            images: vec![],
            archive: None,
            title: String::new(),
            path: PathBuf::new(),
        }
    }

    /// ページ数を取得
    /// * `return` - ページ数
    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// 本が空かどうかを取得
    /// * `return` - 本が空かどうか
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    /// 本をクリア
    pub fn clear(&mut self) {
        self.title = String::new();
        self.images.clear();
        self.archive = None;
        self.path = PathBuf::new();
    }

    /// ファイルのIDを取得
    /// * `return` - ファイルのIDリスト
    pub fn image_ids(&self) -> Vec<u64> {
        self.images.iter().map(|image| *image.id()).collect()
    }

    /// インデックスからファイルを取得
    /// * `index` - インデックス
    /// * `return` - Image のインスタンス
    pub fn get_image_by_index(&self, index: usize) -> Option<&file::Image> {
        self.images.get(index)
    }

    /// インデックスからファイルを取得
    /// * `index` - インデックス
    /// * `return` - Image のインスタンス
    pub fn get_image_by_index_mut(&mut self, index: usize) -> Option<&mut file::Image> {
        self.images.get_mut(index)
    }

    /// インデックスからファイルを設定
    /// * `index` - Images のインデックス（0 ～ len()-1）
    /// * `bytes` - アーカイブから出したバイト列
    pub fn set_image_bytes(&mut self, index: usize, bytes: Vec<u8>) -> error::Result<()> {
        if index >= self.len() { return Ok(()); }
        let image = self.images.get_mut(index).ok_or_else(|| {
            error::GachoError::index_error(index)
        })?;
        image.set_bytes(bytes.into());
        Ok(())
    }

    /// インデックスからファイルを設定
    /// * `ctx` - egui のコンテキスト
    /// * `index` - Images のインデックス（0 ～ len()-1）
    /// * `color_image` - リサイズ後のピクセル配列
    pub fn set_image_texture(&mut self,
        ctx: &egui::Context,
        index: usize,
        color_image: egui::ColorImage,
    ) -> error::Result<()> {
        if index >= self.len() { return Ok(()); }
        let image = self.images.get_mut(index).ok_or_else(|| {
            error::GachoError::index_error(index)
        })?;

        // GPU テクスチャとして読み込み、テクスチャハンドルを取得
        let texture = ctx.load_texture(image.file_name().to_string(), color_image, egui::TextureOptions::default());

        // テクスチャハンドルを設定
        image.set_texture(Some(texture));

        Ok(())
    }

    /// インデックスからファイルを取得
    /// * `index` - インデックス
    /// * `return` - Image のインスタンス
    pub fn ensure_image_by_index(&mut self, index: usize) -> error::Result<Option<file::Image>> {
        // インデックスが範囲外の場合は None を返す
        if index >= self.len() { return Ok(None); }
        let image = self.images.get_mut(index).ok_or_else(|| {
            error::GachoError::index_error(index)
        })?;

        // アーカイブでない場合は、そのまま返す
        if !image.is_archive() || !image.is_empty_bytes() {
            return Ok(Some(image.clone()));
        }

        // バイト列がない場合は、None を返す
        if image.is_empty_bytes() {
            return Ok(None);
        }

        Ok(Some(image.clone()))
    }

    /// ファイル名でindexを取得
    /// * `file_name` - ファイル名
    /// * `return` - index
    pub fn get_index_by_filename(&self, name: &str) -> Option<usize> {
        // ファイル名が一致するindexを取得
        self.images.iter().position(|file| {
            let file_name = if let Some(file_name) = file.path().file_name() {
                file_name.to_string_lossy().into_owned()
            } else {
                return false;
            };
            file_name == name
        })
    }

    /// 本を構築
    /// * `token` - 世代トークン
    /// * `path` - 開くファイルのパス
    /// * `base_dir` - ベースディレクトリ
    pub fn build_entries(&mut self,
        token: &job::GenToken,
        path: PathBuf,
        base_dir: &Path,
    ) -> error::Result<bool> {
        // ファイルのパスを検索して取得
        let mut temp_paths = self.find_make_temp_paths(token, &path, base_dir);

        // ファイルのパスが空の場合は処理を中断
        if temp_paths.is_empty() { return Ok(false); }

        // 本を作成
        self.make_book(token, &path, base_dir, &mut temp_paths)?;

        Ok(true)
    }
}

/// private methods
impl Book {
    /// ファイル名から本のタイトルを取り出す。
    /// 同人形式を先に試し、一致しなければ簡易形式を試す。
    fn extract_book_title(&self, name: &str) -> String {
        for re in [&*file::RE_DOJIN_NAME_PATTERN, &*file::RE_BOOK_NAME_PATTERN] {
            if let Some(title) = re.captures(name).and_then(|c| c.name("title")) {
                return title.as_str().trim().to_string();
            }
        }
        name.trim().to_string()
    }

    /// 本の名前を取得
    /// * `image` - 画像のインスタンス
    /// * `return` - 本の名前（拡張子なしのファイル名）
    fn find_title(&self, path: &mut PathBuf) -> String {
        // アーカイブの場合は、ファイル名を取得
        if file::is_archive(&path) {
            // 拡張子を削除したファイル名を取得
            path.set_extension("");
            file::file_name(path).to_string()
        } else {
            file::file_name(path).to_string()
        }
    }

    /// 本を作成
    /// * `token` - 世代トークン
    /// * `path` - ドロップされたファイルのパス
    /// * `base_dir` - ドロップされたパスの親（相対パスの基準）
    /// * `temp_paths` - ファイルのパス
    /// * `return` - 結果
    fn make_book(&mut self,
        token: &job::GenToken,
        path: &Path,
        base_dir: &Path,
        temp_paths: &mut Vec<PathBuf>,
    ) -> error::Result<bool> {
        // 画像から開いたときは画像だけ、それ以外でアーカイブがあれば先頭の1冊だけ
        let prefer_archive = !file::is_image(&path)
            && temp_paths.iter().any(|p| file::is_archive(p));

        // 一時パス一覧を順番に処理
        for temp in std::mem::take(temp_paths) {
            // キャンセルされた場合は処理を中断
            if token.is_canceled() { return Ok(false); }

            // アーカイブを優先する場合は、アーカイブを先に処理して終了
            if prefer_archive {
                if !file::is_archive(&temp) { continue; }

                // アーカイブの場合は、本の名前を設定
                let title = self.find_title(&mut temp.to_path_buf());
                self.title = self.extract_book_title(&title);

                // Image を作成
                self.image_new(token, &temp, &base_dir)?;
                break;
            }

            // 画像の場合は、画像が来るまで処理を続ける
            if !file::is_image(&temp) { continue; }

            // キャンセルされた場合は処理を中断
            if token.is_canceled() { return Ok(false); }

            // Image を作成
            self.image_new(token, &temp, &base_dir)?;
        }

        Ok(true)
    }

    /// ファイルを検索してパスを保持
    /// * `token` - 世代トークン
    /// * `path` - ドロップされたファイルのパス
    /// * `base_dir` - ドロップされたパスの親（相対パスの基準）
    /// * `return` - ファイルのパス
    fn find_make_temp_paths(&mut self,
        token: &job::GenToken,
        path: &Path,
        base_dir: &Path,
    ) -> Vec<PathBuf> {
        // ファイルのパスを保持
        let mut temp_paths = Vec::new();

        // 画像ファイルの場合
        if file::is_image(&path) {
            if let Some(parent) = path.parent() {
                // 画像ファイルだったら親フォルダ名を本の名前に設定
                let title = file::file_name(&parent);
                self.title = title.to_string();

                // ファイルを検索（同ディレクトリの他のファイルも検索）
                let _ = self.find_file(
                    &mut temp_paths,
                    &token,
                    &parent.to_path_buf(),
                    &base_dir
                );

                // キャンセルされた場合は処理を中断
                if token.is_canceled() { return vec![]; }
            }

        } else {
            // 画像ファイル以外の場合（アーカイブ or ディレクトリ）
            let _ = self.find_file(
                &mut temp_paths,
                &token,
                path,
                &base_dir
            );

            // キャンセルされた場合は処理を中断
            if token.is_canceled() { return vec![]; }
        }

        // ファイルのパスをソート
        temp_paths = file::sort_path(&temp_paths);

        temp_paths
    }

    /// ファイルを検索
    /// * `token` - 世代トークン
    /// * `path` - ドロップされたファイルのパス
    /// * `base_dir` - ドロップされたパスの親（相対パスの基準）
    /// * `return` - ファイルのパス
    fn find_file(&mut self,
        temp_paths: &mut Vec<PathBuf>,
        token: &job::GenToken,
        path: &Path,
        base_dir: &Path,
    ) -> error::Result<()> {
        // キャンセルされた場合は処理を中断
        if token.is_canceled() { return Ok(()); }

        let metadata = path.metadata().map_err(|e| {
            error::GachoError::from_io(e, path.to_path_buf())
        })?;

        // ファイルの場合は、画像を新規作成
        if metadata.is_file() {
            // ファイルのパスを保持
            temp_paths.push(path.to_path_buf());

        // ディレクトリの場合は、ディレクトリの中のファイルを再起で探索
        } else if metadata.is_dir() {
            let entries = match std::fs::read_dir(&path) {
                Ok(entries) => entries,
                Err(e) => return Err(error::GachoError::file_error(e.to_string(), path.to_path_buf())),
            };

            // ディレクトリの中のファイルを探索
            for entry in entries {
                // キャンセルされた場合は処理を中断
                if token.is_canceled() { return Ok(()); }

                let entry = entry.map_err(|e| {
                    error::GachoError::file_error(e.to_string(), path.to_path_buf())
                })?;

                let metadata = entry.path().metadata().map_err(|e| {
                    error::GachoError::file_error(e.to_string(), path.to_path_buf())
                })?;

                // ディレクトリの中のディレクトリはスキップ
                if metadata.is_dir() { continue; }

                // ファイルを検索
                self.find_file(
                    temp_paths,
                    token,
                    &entry.path(),
                    base_dir
                )?;
            }
        }

        Ok(())
    }

    /// 本構造体に入れる画像ファイル情報を新規作成
    /// * `path` - ドロップされたファイルのパス
    /// * `base_dir` - ドロップされたパスの親（相対パスの基準）
    /// * `return` - 結果
    fn image_new(&mut self,
        token: &job::GenToken,
        path: &Path,
        base_dir: &Path,
    ) -> error::Result<()> {
        // 相対パスを取得
        let relative_path = path.strip_prefix(base_dir)
            .unwrap_or(&path)
            .to_path_buf();

        // キャンセルされた場合は処理を中断
        if token.is_canceled() { return Ok(()); }

        // ファイルがアーカイブかどうかを判断
        if file::is_image(&path) {
            self.image_new_image(path, &relative_path)?;
        } else if file::is_archive(&path) {
            self.image_new_archive(path)?;
        }

        Ok(())
    }

    /// 本構造体に入れる画像ファイル情報を新規作成
    /// * `path` - ドロップされたファイルのパス
    /// * `relative_path` - 相対パス
    /// * `return` - 結果
    fn image_new_image(&mut self,
        path: &Path,
        relative_path: &PathBuf,
    ) -> error::Result<()> {
        // ファイルを作成
        let image = file::Image::new(
            path.to_path_buf(),
            relative_path.clone(),
            None,
            None,
            None,
        )?;

        // ファイルを追加
        self.images.push(image);

        // パスを控えておく
        let parent = path.parent().ok_or_else(|| {
            error::GachoError::file_error(
                "Parent not found".to_string(),
                path.to_path_buf()
            )
        })?;
        self.path = parent.to_path_buf();

        Ok(())
    }

    /// 本構造体に入れるアーカイブファイル情報を新規作成
    /// * `path` - ドロップされたファイルのパス
    /// * `return` - 結果
    fn image_new_archive(&mut self, path: &Path) -> error::Result<()> {
        // アーカイブを作成
        let mut archive = file::Archive::new(path.to_path_buf());
        archive.get_info()?;

        // アーカイブ内のファイルを順番に処理
        for file in archive.files() {
            let image = file::Image::new(
                path.to_path_buf(),
                file.relative_path().clone(),
                Some(*file.dimension()),
                None,
                Some(*file.index()),
            )?;

            // ファイルを追加
            self.images.push(image);
        }

        // アーカイブを控えておく
        self.archive = Some(archive);

        // パスを控えておく
        self.path = path.to_path_buf();

        Ok(())
    }
}
