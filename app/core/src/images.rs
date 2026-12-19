//! 取り込み元のフォルダから WRC の画像を選ぶ(設計書 3.「WRC の画像の選び分け」)。
//! 「EA SPORTS™ WRC」フォルダがあればその中の画像だけを選ぶ(見出しは調べない)。無ければフォルダの中の画像を
//! WRC の見出しで選ぶ。アプリのデータフォルダ(screenshots)に中身の同じ画像が既にあるものは数えるだけにする。
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use anyhow::{Error, Result};
use rusqlite::{params, Connection};

use crate::notice::Notice;
use crate::shot::sha1_file;
use crate::text::norm_key;

pub use crate::ocr::is_16_9;

/// WRC のフォルダを探す深さ。取り込み元そのもの(0)から下へ 3 階層まで。
const MAX_DEPTH: usize = 3;
/// 「EA SPORTS™ WRC」を norm_key で照らした形(記号と大文字小文字を無視)。
const WRC_FOLDER_KEY: &str = "easportswrc";
/// create_wrc_folder が作るフォルダ名。
const WRC_FOLDER_NAME: &str = "EA SPORTS WRC";

/// 1 回の走査の結果。`new` はアプリにまだ無い、取り込むべき画像。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Scan {
    pub new: Vec<NewImage>,
    /// アプリの screenshots に中身の同じ画像が既にあったもの。
    pub known: usize,
    /// WRC の画面でないと分かった画像、または読めなかった画像。
    pub skipped: usize,
    /// 読めなかった画像の注意(取り込みは続く)。
    pub warnings: Vec<Notice>,
}

/// 取り込むべき画像。中身の sha1 は走査のときに 1 回だけ計算し、コピーでも使い回す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewImage {
    pub path: PathBuf,
    pub sha1: String,
}

/// 1 枚の判定。
enum Verdict {
    New(NewImage),
    /// アプリに中身の同じものが既にある
    Known,
    /// 取り込まない(前に WRC でないと覚えた、または見出しが読めなかった)
    Skipped,
    /// WRC でないと分かった。走査の最後に覚える(途中で止まったら DB は変えない)。
    NotWrc { path: PathBuf, size: u64, mtime: i64 },
    /// 読めなかった(注意を出して飛ばす)
    Unreadable { name: String, error: std::io::Error },
}

fn is_hidden(name: &OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

fn is_wrc_folder(path: &Path) -> bool {
    path.file_name().is_some_and(|n| norm_key(&n.to_string_lossy()) == WRC_FOLDER_KEY)
}

/// 直下の(隠れていない)フォルダ。名前順。シンボリックリンクは辿らない。
fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| !is_hidden(&e.file_name()) && e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    dirs
}

/// dir の中(dir 自身を含め 3 階層まで)から「EA SPORTS™ WRC」フォルダを探す。浅いものを優先する。
pub fn wrc_folder(dir: &Path) -> Option<PathBuf> {
    let mut level = vec![dir.to_path_buf()];
    for depth in 0..=MAX_DEPTH {
        if let Some(hit) = level.iter().find(|p| is_wrc_folder(p)) {
            return Some(hit.clone());
        }
        if depth == MAX_DEPTH {
            break;
        }
        level = level.iter().flat_map(|p| child_dirs(p)).collect();
    }
    None
}

/// 隠れていないファイルを再帰的に集める。シンボリックリンクは辿らない(循環しないように)。
fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if is_hidden(&e.file_name()) {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => files_under(&e.path(), out),
            Ok(t) if t.is_file() => out.push(e.path()),
            _ => {}
        }
    }
}

/// png / jpg / jpeg(大小は問わない)。
fn is_image(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        let e = e.to_string_lossy().to_lowercase();
        e == "png" || e == "jpg" || e == "jpeg"
    })
}

/// アプリの screenshots の中の画像(再帰的。名前順)。取り込んだ画像の一覧に使う。
pub fn stored_images(data_dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    files_under(&data_dir.join("screenshots"), &mut files);
    files.retain(|p| is_image(p));
    files.sort();
    files
}

/// 候補の画像。WRC のフォルダがあればその中、無ければ dir の中を再帰的に。名前順。
pub fn candidates(dir: &Path) -> Vec<PathBuf> {
    let root = wrc_folder(dir).unwrap_or_else(|| dir.to_path_buf());
    let mut files = Vec::new();
    files_under(&root, &mut files);
    files.retain(|p| is_image(p));
    files.sort();
    files
}

fn mtime_secs(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// アプリの screenshots にある画像を大きさで分ける。名前は `_2` などで変わるので、名前では照らさない。
fn app_index(data_dir: &Path) -> HashMap<u64, Vec<PathBuf>> {
    let mut files = Vec::new();
    files_under(&data_dir.join("screenshots"), &mut files);
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for f in files {
        if let Ok(meta) = fs::metadata(&f) {
            by_size.entry(meta.len()).or_default().push(f);
        }
    }
    by_size
}

/// アプリにあるか。大きさが合うものだけ sha1 を比べる。アプリの画像の sha1 は 1 回だけ計算する。
/// 読めないアプリの画像は一致しないものとして扱う(同じ画像は ingest が注意を出す)。
struct AppImages {
    by_size: HashMap<u64, Vec<PathBuf>>,
    sha: HashMap<PathBuf, String>,
}

impl AppImages {
    fn new(data_dir: &Path) -> Self {
        AppImages { by_size: app_index(data_dir), sha: HashMap::new() }
    }

    fn has(&mut self, sha1: &str, size: u64) -> bool {
        let Some(same_size) = self.by_size.get(&size) else {
            return false;
        };
        for p in same_size {
            if !self.sha.contains_key(p) {
                match sha1_file(p) {
                    Ok(s) => {
                        self.sha.insert(p.clone(), s);
                    }
                    Err(_) => continue,
                }
            }
            if self.sha[p] == sha1 {
                return true;
            }
        }
        false
    }
}

/// 対象外の記録の版。窓を撮った画像(黒帯の中にゲームの画面)を読めるようになる前の「対象外」は、一度だけ忘れて調べ直す。
const SKIPPED_REV: &str = "2";

fn forget_old_skips(con: &Connection) -> Result<()> {
    let rev: Option<String> = con.query_row("SELECT value FROM meta WHERE key = 'skipped_rev'", [], |r| r.get(0)).ok();
    if rev.as_deref() != Some(SKIPPED_REV) {
        con.execute("DELETE FROM skipped_images", [])?;
        con.execute("INSERT OR REPLACE INTO meta VALUES ('skipped_rev', ?1)", [SKIPPED_REV])?;
    }
    Ok(())
}

fn is_skipped(con: &Connection, path: &Path, size: u64, mtime: i64) -> Result<bool> {
    let n: i64 = con.query_row(
        "SELECT COUNT(*) FROM skipped_images WHERE path = ?1 AND size = ?2 AND mtime = ?3",
        params![path.to_string_lossy(), size as i64, mtime],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

fn remember_skipped(con: &Connection, path: &Path, size: u64, mtime: i64) -> Result<()> {
    con.execute(
        "INSERT OR IGNORE INTO skipped_images (path, size, mtime) VALUES (?1, ?2, ?3)",
        params![path.to_string_lossy(), size as i64, mtime],
    )?;
    Ok(())
}

/// 1 枚を判定する。DB は読むだけで、書かない(書くのは scan の最後)。
fn judge(
    path: &Path,
    con: &Connection,
    in_wrc_folder: bool,
    apps: &mut AppImages,
    header_check: &mut impl FnMut(&Path) -> Option<bool>,
) -> Result<Verdict> {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(error) => return Ok(Verdict::Unreadable { name: file_name(path), error }),
    };
    let (size, mtime) = (meta.len(), mtime_secs(&meta));
    if !in_wrc_folder && is_skipped(con, path, size, mtime)? {
        return Ok(Verdict::Skipped);
    }
    let sha1 = match sha1_file(path) {
        Ok(s) => s,
        Err(error) => return Ok(Verdict::Unreadable { name: file_name(path), error }),
    };
    if apps.has(&sha1, size) {
        return Ok(Verdict::Known);
    }
    if !in_wrc_folder {
        match header_check(path) {
            Some(true) => {}
            Some(false) => return Ok(Verdict::NotWrc { path: path.to_path_buf(), size, mtime }),
            None => return Ok(Verdict::Skipped),
        }
    }
    Ok(Verdict::New(NewImage { path: path.to_path_buf(), sha1 }))
}

/// 取り込み元を走査して、取り込むべき画像を選ぶ。
/// `header_check` は WRC の見出しを調べる(OcrEngine の quick_header が使える)。Some(true) = WRC、
/// Some(false) = WRC でない(skipped_images に覚えて次から飛ばす)、None = 読めない(覚えない)。
/// WRC のフォルダの中の画像は見出しを調べない。候補 1 つごとに `progress(done, total)` を呼ぶ。
/// `cancel` が立ったら None を返す。そのときは skipped_images に何も書いていない(何もコピーしない)。
pub fn scan(
    dir: &Path,
    data_dir: &Path,
    con: &Connection,
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize),
    mut header_check: impl FnMut(&Path) -> Option<bool>,
) -> Result<Option<Scan>> {
    forget_old_skips(con)?;
    let in_wrc_folder = wrc_folder(dir).is_some();
    let files = candidates(dir);
    let total = files.len();
    let mut apps = AppImages::new(data_dir);
    let mut out = Scan::default();
    let mut not_wrc = Vec::new();
    for (i, path) in files.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        match judge(path, con, in_wrc_folder, &mut apps, &mut header_check)? {
            Verdict::New(img) => out.new.push(img),
            Verdict::Known => out.known += 1,
            Verdict::Skipped => out.skipped += 1,
            Verdict::NotWrc { path, size, mtime } => {
                not_wrc.push((path, size, mtime));
                out.skipped += 1;
            }
            Verdict::Unreadable { name, error } => {
                out.warnings.push(Notice::new("notice-read", &[("name", name.as_str()), ("error", error.to_string().as_str())]));
                out.skipped += 1;
            }
        }
        progress(i + 1, total);
    }
    for (path, size, mtime) in &not_wrc {
        remember_skipped(con, path, *size, *mtime)?;
    }
    Ok(Some(out))
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// フォルダ名・ファイル名を、パスの一部として安全な形にする。区切り文字を `_` に変え、'.' で始めない。
fn safe_component(s: &str) -> String {
    let mut t: String = s
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    if t.is_empty() || t.starts_with('.') {
        t.insert(0, '_');
    }
    t
}

/// コピーの結果。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Copied {
    /// コピー先(中身が同じものが既にあれば、そのパス)
    pub dests: Vec<PathBuf>,
    /// コピーできなかった画像の注意(その画像は飛ばした)
    pub failures: Vec<Notice>,
}

/// src を folder に置く。同じ名前で中身が違えば `_2`、`_3` … を付け、中身が同じものが既にあればそれを返す。
fn place_copy(src: &Path, src_sha: &str, folder: &Path, name: &str) -> Result<PathBuf> {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut n = 1u32;
    loop {
        let file = if n == 1 { name.to_string() } else { format!("{stem}_{n}{ext}") };
        let dest = folder.join(file);
        if !dest.exists() {
            fs::copy(src, &dest).map_err(|e| Notice::failed("notice-copy", &[("name", &file_name(src))], &Error::new(e)))?;
            return Ok(dest);
        }
        if sha1_file(&dest)? == src_sha {
            return Ok(dest);
        }
        n += 1;
    }
}

/// 選んだ画像を `data_dir/screenshots/<元の親フォルダ名>/<ファイル名>` にコピーする。
/// 1 枚ずつ行い、コピーできなかった画像は注意に入れて飛ばす(ほかの画像は続けてコピーする)。
pub fn copy_into(images: &[NewImage], data_dir: &Path) -> Copied {
    let mut out = Copied::default();
    for img in images {
        match copy_one(img, data_dir) {
            Ok(dest) => out.dests.push(dest),
            // コピーの失敗は、もとが注意(名前つき)ならそのまま、そうでなければ名前をつけて出す
            Err(e) => out.failures.push(match e.downcast::<Notice>() {
                Ok(notice) => notice,
                Err(e) => Notice::failed("notice-copy", &[("name", &file_name(&img.path))], &e),
            }),
        }
    }
    out
}

fn copy_one(img: &NewImage, data_dir: &Path) -> Result<PathBuf> {
    let src = &img.path;
    let parent = src
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = src
        .file_name()
        .ok_or_else(|| Notice::new("notice-no-file-name", &[("path", &src.display().to_string())]))?
        .to_string_lossy()
        .into_owned();
    let folder = data_dir.join("screenshots").join(safe_component(&parent));
    fs::create_dir_all(&folder)?;
    place_copy(src, &img.sha1, &folder, &safe_component(&name))
}

/// `dir/EA SPORTS WRC` を作って返す(既にあれば何もしない)。
pub fn create_wrc_folder(dir: &Path) -> Result<PathBuf> {
    let folder = dir.join(WRC_FOLDER_NAME);
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn touch(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn open_db(dir: &Path) -> Connection {
        crate::db::connect(&dir.join("wrc.db")).unwrap()
    }

    fn sorted(mut v: Vec<PathBuf>) -> Vec<PathBuf> {
        v.sort();
        v
    }

    fn new_image(path: &Path) -> NewImage {
        NewImage { path: path.to_path_buf(), sha1: sha1_file(path).unwrap() }
    }

    fn paths_of(images: &[NewImage]) -> Vec<PathBuf> {
        images.iter().map(|i| i.path.clone()).collect()
    }

    fn run_scan(dir: &Path, data: &Path, con: &Connection, header: impl FnMut(&Path) -> Option<bool>) -> Scan {
        scan(dir, data, con, &AtomicBool::new(false), |_, _| {}, header).unwrap().expect("取り消されていない")
    }

    #[test]
    fn wrc_folder_is_found_within_three_levels() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        assert_eq!(wrc_folder(root), None);

        touch(&root.join("a/b/EA SPORTS™ WRC/x.png"), b"1");
        assert_eq!(wrc_folder(root), Some(root.join("a/b/EA SPORTS™ WRC")));
        // 取り込み元そのものが WRC のフォルダなら、それ
        assert_eq!(wrc_folder(&root.join("a/b/EA SPORTS™ WRC")), Some(root.join("a/b/EA SPORTS™ WRC")));

        let deep = tempfile::tempdir().unwrap();
        touch(&deep.path().join("a/b/c/EA SPORTS WRC/x.png"), b"1");
        assert_eq!(wrc_folder(deep.path()), None, "4 階層目は見ない");

        let hidden = tempfile::tempdir().unwrap();
        fs::create_dir_all(hidden.path().join(".EA SPORTS WRC")).unwrap();
        assert_eq!(wrc_folder(hidden.path()), None, "隠しフォルダは見ない");
    }

    #[test]
    fn candidates_inside_wrc_folder_only() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        let wrc = root.join("EA SPORTS™ WRC");
        touch(&wrc.join("a.png"), b"a");
        touch(&wrc.join("b.JPG"), b"b");
        touch(&wrc.join("c.jpeg"), b"c");
        touch(&wrc.join("d.txt"), b"d");
        touch(&wrc.join("e.webp"), b"e");
        touch(&wrc.join("sub/f.Png"), b"f");
        touch(&wrc.join(".cache/hidden.png"), b"h");
        touch(&root.join("other.png"), b"o");

        let want = sorted(vec![wrc.join("a.png"), wrc.join("b.JPG"), wrc.join("c.jpeg"), wrc.join("sub/f.Png")]);
        assert_eq!(sorted(candidates(root)), want);
    }

    #[test]
    fn candidates_without_wrc_folder_walk_the_whole_folder() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        touch(&root.join("top.png"), b"t");
        touch(&root.join("sub/deep/x.jpg"), b"x");
        touch(&root.join("notes.md"), b"m");
        touch(&root.join(".hidden/h.png"), b"h");
        let want = sorted(vec![root.join("top.png"), root.join("sub/deep/x.jpg")]);
        assert_eq!(sorted(candidates(root)), want);
    }

    #[test]
    fn scan_inside_wrc_folder_does_not_check_headers_and_known_images_are_counted() {
        let t = tempfile::tempdir().unwrap();
        let (root, data) = (t.path().join("src"), t.path().join("data"));
        touch(&root.join("EA SPORTS™ WRC/a.png"), b"A");
        touch(&root.join("EA SPORTS™ WRC/b.png"), b"B");
        touch(&root.join("loose.png"), b"L");
        let con = open_db(t.path());

        let first = run_scan(&root, &data, &con, |_| panic!("WRC のフォルダの中では見出しを調べない"));
        assert_eq!(first.new.len(), 2);
        assert_eq!((first.known, first.skipped), (0, 0));

        copy_into(&first.new, &data);
        let second = run_scan(&root, &data, &con, |_| panic!("WRC のフォルダの中では見出しを調べない"));
        assert!(second.new.is_empty());
        assert_eq!(second.known, 2);
    }

    #[test]
    fn scan_checks_headers_remembers_skipped_and_skips_them_next_time() {
        let t = tempfile::tempdir().unwrap();
        let (root, data) = (t.path().join("src"), t.path().join("data"));
        touch(&root.join("a.png"), b"A");
        touch(&root.join("wide.png"), b"W"); // 21:9 の画面を想定(見出しで弾く)
        touch(&root.join("sub/c.jpg"), b"C"); // 読めない画像を想定
        touch(&root.join("note.txt"), b"x");
        touch(&root.join(".hidden/h.png"), b"h");
        let con = open_db(t.path());

        let calls = RefCell::new(Vec::<String>::new());
        let check = |p: &Path| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            calls.borrow_mut().push(name.clone());
            match name.as_str() {
                "wide.png" => Some(false),
                "c.jpg" => None,
                _ => Some(true),
            }
        };
        let first = run_scan(&root, &data, &con, check);
        assert_eq!(paths_of(&first.new), vec![root.join("a.png")]);
        assert_eq!((first.known, first.skipped), (0, 2));
        assert_eq!(*calls.borrow(), vec!["a.png", "c.jpg", "wide.png"]);
        let remembered: i64 = con.query_row("SELECT COUNT(*) FROM skipped_images", [], |r| r.get(0)).unwrap();
        assert_eq!(remembered, 1, "読めなかった画像は覚えない");

        copy_into(&first.new, &data);
        calls.borrow_mut().clear();
        let second = run_scan(&root, &data, &con, check);
        // a.png はアプリに同じものがあるので見出しを見ない。wide.png は skipped_images で飛ばす。c.jpg は読めないまま
        assert_eq!(*calls.borrow(), vec!["c.jpg"]);
        assert!(second.new.is_empty());
        assert_eq!((second.known, second.skipped), (1, 2));
    }

    #[test]
    fn scan_reports_progress_for_each_candidate() {
        let t = tempfile::tempdir().unwrap();
        let (root, data) = (t.path().join("src"), t.path().join("data"));
        touch(&root.join("a.png"), b"A");
        touch(&root.join("b.png"), b"B");
        touch(&root.join("c.png"), b"C");
        let con = open_db(t.path());

        let seen = RefCell::new(Vec::new());
        let got = scan(&root, &data, &con, &AtomicBool::new(false), |d, n| seen.borrow_mut().push((d, n)), |_| Some(true));
        assert_eq!(got.unwrap().unwrap().new.len(), 3);
        assert_eq!(*seen.borrow(), vec![(1, 3), (2, 3), (3, 3)]);
    }

    #[test]
    fn cancel_stops_the_scan_and_remembers_nothing() {
        let t = tempfile::tempdir().unwrap();
        let (root, data) = (t.path().join("src"), t.path().join("data"));
        touch(&root.join("a.png"), b"A");
        touch(&root.join("b.png"), b"B");
        touch(&root.join("c.png"), b"C");
        let con = open_db(t.path());

        let cancel = AtomicBool::new(false);
        let checks = RefCell::new(0);
        // 2 枚目の見出しを調べたあと止める。1 枚目は WRC でないと分かっているが、覚えてはいけない
        let header = |_: &Path| {
            *checks.borrow_mut() += 1;
            if *checks.borrow() == 2 {
                cancel.store(true, Ordering::Relaxed);
            }
            Some(false)
        };
        let got = scan(&root, &data, &con, &cancel, |_, _| {}, header).unwrap();
        assert!(got.is_none(), "取り消されたので結果は無い");
        assert_eq!(*checks.borrow(), 2, "3 枚目の前で止まる");
        let remembered: i64 = con.query_row("SELECT COUNT(*) FROM skipped_images", [], |r| r.get(0)).unwrap();
        assert_eq!(remembered, 0);
    }

    #[cfg(unix)] // 権限で読めないファイルを作るのは Unix だけ
    #[test]
    fn unreadable_source_is_skipped_with_a_warning() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let (root, data) = (t.path().join("src"), t.path().join("data"));
        touch(&root.join("a.png"), b"A");
        touch(&root.join("bad.png"), b"B");
        let bad = root.join("bad.png");
        fs::set_permissions(&bad, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::File::open(&bad).is_ok() {
            // root などで権限に関係なく読める環境では、読めない画像は作れないので飛ばす
            eprintln!("skip: 権限 000 でも読めるので、読めない画像のテストは飛ばします");
            fs::set_permissions(&bad, fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }
        let con = open_db(t.path());
        let got = run_scan(&root, &data, &con, |_| Some(true));
        assert_eq!(paths_of(&got.new), vec![root.join("a.png")]);
        assert_eq!(got.skipped, 1);
        assert_eq!(got.warnings.len(), 1, "{:?}", got.warnings);
        assert!(got.warnings[0].text(crate::i18n::Tr(crate::settings::Lang::Ja)).contains("bad.png"));
    }

    #[test]
    fn copy_failure_is_reported_and_other_images_are_still_copied() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        // 親フォルダ名 "x" のコピー先のフォルダが作れないように、同じ名前のファイルを置く
        fs::create_dir_all(data.join("screenshots")).unwrap();
        fs::write(data.join("screenshots/x"), b"not a folder").unwrap();
        let blocked = t.path().join("x/a.png");
        let fine = t.path().join("y/b.png");
        touch(&blocked, b"one");
        touch(&fine, b"two");

        let copied = copy_into(&[new_image(&blocked), new_image(&fine)], &data);
        assert_eq!(copied.dests, vec![data.join("screenshots/y/b.png")]);
        assert_eq!(copied.failures.len(), 1, "{:?}", copied.failures);
        assert!(copied.failures[0].text(crate::i18n::Tr(crate::settings::Lang::Ja)).contains("a.png"));
    }

    #[test]
    fn copy_into_keeps_same_name_different_content_apart() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        let one = t.path().join("x/a.png");
        let two = t.path().join("y/x/a.png");
        let again = t.path().join("z/x/a.png");
        touch(&one, b"one");
        touch(&two, b"two");
        touch(&again, b"one");

        let copied = copy_into(&[new_image(&one), new_image(&two), new_image(&again)], &data);
        assert!(copied.failures.is_empty());
        let folder = data.join("screenshots/x");
        assert_eq!(copied.dests, vec![folder.join("a.png"), folder.join("a_2.png"), folder.join("a.png")]);
        assert_eq!(fs::read(folder.join("a.png")).unwrap(), b"one");
        assert_eq!(fs::read(folder.join("a_2.png")).unwrap(), b"two");
    }

    #[test]
    fn unsafe_names_stay_inside_the_folder() {
        assert_eq!(safe_component("../evil"), "_.._evil");
        assert!(!safe_component("a/b\\c:d").contains(['/', '\\', ':']));
        assert_eq!(safe_component(""), "_");
        assert!(safe_component(".hidden").starts_with('_'));
    }

    #[test]
    fn create_wrc_folder_is_found_afterwards() {
        let t = tempfile::tempdir().unwrap();
        let folder = create_wrc_folder(t.path()).unwrap();
        assert_eq!(folder, t.path().join("EA SPORTS WRC"));
        assert!(folder.is_dir());
        assert_eq!(wrc_folder(t.path()), Some(folder));
    }
}
