mod extension;
mod open_files;
mod book;
mod image;
mod archive;
mod library;

pub(crate) use extension::Extension;
pub(crate) use open_files::OpenFiles;
pub(crate) use book::Book;
pub(crate) use image::Image;
pub(crate) use archive::Archive;
pub(crate) use library::Library;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::iter::Peekable;
use regex::Regex;

/// 同人形式: (カテゴリ)[著者]タイトル(ジャンル)[備考]
/// 例:
/// - `(カテゴリ)[著者]タイトル(ジャンル)`
/// - `(カテゴリ)[著者]タイトル(ジャンル)[備考]`
/// - `(カテゴリ)[著者(別名)]タイトル(ジャンル)`
/// - `(カテゴリ)[著者(別名)]タイトル(ジャンル)[備考]`
pub(crate) static RE_DOJIN_NAME_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\((?P<category>[^)]+)\)\s*\[(?P<author>[^\]]+)\]\s*(?P<title>.+)\((?P<genre>[^)]+)\)(?P<notes>(?:\s*\[[^\]]+\])*)\s*$").unwrap()
});

/// 簡易形式: [著者]タイトル
/// 例:
/// - `[著者]タイトル`
/// - `[著者(別名)]タイトル`
/// - `(カテゴリ)[著者]タイトル`
/// - `(カテゴリ)[著者(別名)]タイトル`
pub(crate) static RE_BOOK_NAME_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\((?P<category>[^)]+)\)\s*)?\[(?P<author>[^\]]+)\]\s*(?P<title>.+)\s*$").unwrap()
});

/// ファイル名を取得
/// * `path` - ファイルのパス
/// * `return` - ファイル名
pub(crate) fn file_name(path: &Path) -> std::borrow::Cow<'_, str> {
    path.file_name().map(|f| f.to_string_lossy()).unwrap_or_default()
}

/// ファイルが画像かどうかを判断
/// * `path` - ファイルのパス
/// * `return` - ファイルが画像かどうか
pub(crate) fn is_image(path: &Path) -> bool {
    let Some(ext) = path.extension() else {
        return false;
    };

    let Some(ext) = ext.to_str() else {
        return false;
    };

    self::extension::Extension::to_image_vec().iter().any(|e| e.eq_ignore_ascii_case(ext))
}

/// ファイルがアーカイブかどうかを判断
/// * `path` - ファイルのパス
/// * `return` - ファイルがアーカイブかどうか
pub(crate) fn is_archive(path: &Path) -> bool {
    let Some(ext) = path.extension() else {
        return false;
    };

    let Some(ext) = ext.to_str() else {
        return false;
    };

    self::extension::Extension::to_archive_vec().iter().any(|e| e.eq_ignore_ascii_case(ext))
}

/// ファイルが隠しファイルかどうかをチェックする
/// * `path` - ファイルのパス
/// * `return` - ファイルが隠しファイルかどうか
pub(crate) fn is_hidden_entry(path: &Path) -> bool {
    path.components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        s.starts_with('.') || s == "__MACOSX"
    })
}

/// パスをソートする
///
/// 自然順で並び替える
/// 全角 ASCII（U+FF01〜U+FF5E）を半角へ揃えてから比べる。Finder と Windows は幅の違いを無視する。
///
/// * `path` - パスのベクター
/// * `return` - ソートされたパスのベクター
pub(crate) fn sort_path(paths: &Vec<PathBuf>) -> Vec<PathBuf> {
    let mut temp_paths = paths.clone();
    // パスで並び替え
    temp_paths.sort_by(cmp_paths);
    temp_paths
}

/// パスを自然順で比較
/// * `a` - 比較するパス
/// * `b` - 比較するパス
/// * `return` - 比較結果
pub(crate) fn cmp_paths(a: &PathBuf, b: &PathBuf) -> std::cmp::Ordering {
    cmp_natural(&a.to_string_lossy(), &b.to_string_lossy()).then(a.cmp(b))
}

/// 自然順で比較
/// * `a` - 比較する文字列
/// * `b` - 比較する文字列
/// * `return` - 比較結果
fn cmp_natural(a: &str, b: &str) -> std::cmp::Ordering {
    // 全角 ASCII を半角に揃えてから比べる。Finder と Windows は幅の違いを無視する。
    let mut a = a.chars().map(fold_fullwidth_ascii).peekable();
    let mut b = b.chars().map(fold_fullwidth_ascii).peekable();

    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(ac), Some(bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let cmp = read_number(&mut a).cmp(&read_number(&mut b));
                if cmp != std::cmp::Ordering::Equal {
                    return cmp;
                }
            }
            _ => {
                let cmp = read_text(&mut a).cmp(&read_text(&mut b));
                if cmp != std::cmp::Ordering::Equal {
                    return cmp;
                }
            }
        }
    }
}

/// 数字を読み込む
/// * `chars` - 文字列
/// * `return` - 読み込んだ数字
fn read_number<I>(chars: &mut Peekable<I>) -> u64
where
    I: Iterator<Item = char>,
{
    let mut num = 0;
    while let Some(c) = chars.peek() {
        if !c.is_ascii_digit() {
            break;
        }
        num = num * 10 + (c.to_digit(10).unwrap() as u64);
        chars.next();
    }
    num
}

/// テキストを読み込む
/// * `chars` - 文字列
/// * `return` - 読み込んだテキスト
fn read_text<I>(chars: &mut Peekable<I>) -> String
where
    I: Iterator<Item = char>,
{
    let mut text = String::new();
    while let Some(c) = chars.peek() {
        if c.is_ascii_digit() {
            break;
        }
        text.push(*c);
        chars.next();
    }
    text
}

/// 全角 ASCII（U+FF01〜U+FF5E）を半角へ揃える。
/// * `c` - 文字
/// * `return` - 半角に揃えた文字
fn fold_fullwidth_ascii(c: char) -> char {
    match c as u32 {
        code @ 0xFF01..=0xFF5E => char::from_u32(code - 0xFEE0).unwrap(),
        _ => c,
    }
}
