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
    /// * `index`: 最後に読んだページインデックス
    /// * `return`: 成功したかどうか
    pub fn save_last_index(&mut self,
        path: &Path,
        index: usize
    ) -> error::Result<bool> {
        let id = self.get_id_by_path(path)?;
        if id.is_none() {
            self.insert_index(path, index)
        } else {
            self.update_index(id.unwrap(), index)
        }
    }

    /// 全ての本を取得
    /// * `return`: 本のパスと最後に読んだページインデックス
    pub fn get_all(&self) -> error::Result<Vec<(PathBuf, usize)>> {
        self.get_books()
    }

    /// 本を取得
    /// * `path`: 本のパス
    /// * `return`: 最後に読んだページインデックス
    pub fn get_index_by_path(&self, path: &Path) -> error::Result<Option<usize>> {
        let books_last_index = self.get_all()?;
        let last_index = books_last_index.iter().find(|(p, _)| p == &path).map(|(_, p)| p).copied();

        if last_index.is_none() { return Ok(None); }

        Ok(Some(last_index.unwrap()))
    }
}

/// private methods
impl Book {
    /// 本を取得
    /// * `return`: 本のパスと最後に読んだページインデックス
    fn get_books(&self) -> error::Result<Vec<(PathBuf, usize)>> {
        let mut stmt = self.conn
            .prepare("SELECT `path`, `index` FROM `books`")
            .map_err(|e| error::GachoError::database_error(e.to_string()))?;

        let rows = stmt.query_map([], |row| {
            let path: String = row.get(0)?;
            let index: u32 = row.get(1)?;
            Ok((PathBuf::from(path), index as usize))
        }).map_err(|e| error::GachoError::database_error(e.to_string()))?;

        let mut results = Vec::new();
        for row in rows {
            let (path, index) = row.map_err(|e| error::GachoError::database_error(e.to_string()))?;
            results.push((path, index));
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
    /// * `index`: 最後に読んだページインデックス
    /// * `return`: 成功したかどうか
    fn insert_index(&mut self, path: &Path, index: usize) -> error::Result<bool> {
        // パラメータを準備
        let path = path.to_string_lossy().to_string();
        if path.is_empty() { return Ok(false); }

        let created_at = chrono::Local::now().to_string();
        let updated_at = chrono::Local::now().to_string();

        // SQL を準備
        let mut stmt = self.conn.prepare(
            "INSERT INTO `books` (
                `path`,
                `index`,
                `created_at`,
                `updated_at`
            ) VALUES (?, ?, ?, ?)"
        ).map_err(|e| error::GachoError::database_error(e.to_string()))?;

        // 最後に読んだページを保存
        stmt.execute([
            &path,
            &index.to_string(),
            &created_at,
            &updated_at
        ]).map_err(|e| error::GachoError::database_error(e.to_string()))?;

        // println!("{}", stmt.expanded_sql().unwrap_or_default());

        Ok(true)
    }

    /// 最後に読んだページを更新
    /// * `id`: 本のID
    /// * `index`: 最後に読んだページインデックス
    /// * `return`: 成功したかどうか
    fn update_index(&mut self, id: usize, index: usize) -> error::Result<bool> {
        // パラメータを準備
        let updated_at = chrono::Local::now().to_string();

        // SQL を準備
        let mut stmt = self.conn.prepare(
            "UPDATE `books` SET
                `index` = ?,
                `updated_at` = ?
                WHERE `id` = ?"
        ).map_err(|e| error::GachoError::database_error(e.to_string()))?;

        // 最後に読んだページを更新
        stmt.execute([&index.to_string(), &updated_at, &id.to_string()]).map_err(|e| {
            error::GachoError::database_error(e.to_string())
        })?;

        // println!("{}", stmt.expanded_sql().unwrap_or_default());

        Ok(true)
    }
}
