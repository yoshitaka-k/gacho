use std::path::{Path, PathBuf};
use rusqlite::{Connection, OptionalExtension};
use crate::{error, model};

/// 本のモデル
pub(crate) struct Book {
    conn: Connection,
}

/// public methods
impl Book {
    /// 新しい本のモデルを作成
    pub fn new() -> Self {
        Self {
            conn: model::Model::connection(),
        }
    }

    /// 最後に読んだページを保存
    /// * `path`: 本のパス
    /// * `page`: 最後に読んだページ
    /// * `return`: 成功したかどうか
    pub fn save_last_page(&mut self,
        path: &Path,
        page: usize
    ) -> error::Result<bool> {
        let id = self.get_id_by_path(path)?;
        if id.is_none() {
            self.insert_page(path, page)
        } else {
            self.update_page(id.unwrap(), page)
        }
    }

    /// 全ての本を取得
    /// * `return`: 本のパスと最後に読んだページ
    pub fn get_all(&self) -> error::Result<Vec<(PathBuf, usize)>> {
        self.get_books()
    }

    /// 本を取得
    /// * `path`: 本のパス
    /// * `return`: 最後に読んだページ
    pub fn get_page_by_path(&self, path: &Path) -> error::Result<Option<usize>> {
        let books_last_page = self.get_all()?;
        let last_page = books_last_page.iter().find(|(p, _)| p == &path).map(|(_, p)| p).copied();

        if last_page.is_none() { return Ok(None); }

        Ok(Some(last_page.unwrap()))
    }
}

/// private methods
impl Book {
    /// 本を取得
    /// * `return`: 本のパスと最後に読んだページ
    fn get_books(&self) -> error::Result<Vec<(PathBuf, usize)>> {
        let mut stmt = self.conn
            .prepare("SELECT `path`, `page` FROM `books`")
            .map_err(|e| error::GachoError::database_error(e.to_string()))?;

        let rows = stmt.query_map([], |row| {
            let path: String = row.get(0)?;
            let page: u32 = row.get(1)?;
            Ok((PathBuf::from(path), page as usize))
        }).map_err(|e| error::GachoError::database_error(e.to_string()))?;

        let mut results = Vec::new();
        for row in rows {
            let (path, page) = row.map_err(|e| error::GachoError::database_error(e.to_string()))?;
            results.push((path, page));
        }

        Ok(results)
    }

    /// 最後に読んだページを取得
    /// * `path`: 本のパス
    /// * `return`: 本ID
    fn get_id_by_path(&self, path: &Path) -> error::Result<Option<usize>> {
        let mut stmt = self.conn
            .prepare("SELECT `id` FROM `books` WHERE `path` = ?")
            .map_err(|e| error::GachoError::database_error(e.to_string()))?;

        self.query_row(&mut stmt, path)
    }

    /// クエリを実行して結果を取得
    /// * `stmt`: ステートメント
    /// * `path`: 本のパス
    /// * `return`: 結果
    fn query_row(&self, stmt: &mut rusqlite::Statement<'_>, path: &Path) -> error::Result<Option<usize>> {
        let path = path.to_string_lossy().to_string();
        if path.is_empty() { return Ok(None); }

        // 該当行がなければ None にする
        let result: Option<i64> = stmt
            .query_row([&path], |row| row.get(0))
            .optional()
            .map_err(|e| error::GachoError::database_error(e.to_string()))?;

        // println!("{}", stmt.expanded_sql().unwrap_or_default());

        Ok(result.map(|result| result as usize))
    }

    /// 最後に読んだページを保存
    /// * `path`: 本のパス
    /// * `page`: 最後に読んだページ
    /// * `return`: 成功したかどうか
    fn insert_page(&mut self, path: &Path, page: usize) -> error::Result<bool> {
        // パラメータを準備
        let path = path.to_string_lossy().to_string();
        if path.is_empty() { return Ok(false); }

        let created_at = chrono::Local::now().to_string();
        let updated_at = chrono::Local::now().to_string();

        // SQL を準備
        let mut stmt = self.conn.prepare(
            "INSERT INTO `books` (
                `path`,
                `page`,
                `created_at`,
                `updated_at`
            ) VALUES (?, ?, ?, ?)"
        ).map_err(|e| error::GachoError::database_error(e.to_string()))?;

        // 最後に読んだページを保存
        stmt.execute([
            &path,
            &page.to_string(),
            &created_at,
            &updated_at
        ]).map_err(|e| error::GachoError::database_error(e.to_string()))?;

        // println!("{}", stmt.expanded_sql().unwrap_or_default());

        Ok(true)
    }

    /// 最後に読んだページを更新
    /// * `id`: 本のID
    /// * `page`: 最後に読んだページ
    /// * `return`: 成功したかどうか
    fn update_page(&mut self, id: usize, page: usize) -> error::Result<bool> {
        // パラメータを準備
        let updated_at = chrono::Local::now().to_string();

        // SQL を準備
        let mut stmt = self.conn.prepare(
            "UPDATE `books` SET `page` = ?, `updated_at` = ? WHERE `id` = ?"
        ).map_err(|e| error::GachoError::database_error(e.to_string()))?;

        // 最後に読んだページを更新
        stmt.execute([&page.to_string(), &updated_at, &id.to_string()]).map_err(|e| {
            error::GachoError::database_error(e.to_string())
        })?;

        // println!("{}", stmt.expanded_sql().unwrap_or_default());

        Ok(true)
    }
}
