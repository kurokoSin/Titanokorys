//! 画面の答え合わせの共通部品(pages_parity.rs と pages_parity_real.rs が使う)。
//! 同じ DB のコピーに対して、Python 版(python/webapp.py を private/tools/render_pages.py で描く)と
//! Rust 版(router::handle)で同じ URL を描き、HTML を比べる。
//! 読み込み元の tests/common/mod.rs とは別に、#[path] で必要なテストだけが取り込む。
#![allow(dead_code)] // 取り込み先ごとに使う部分が違う

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::Connection;
use titanokorys_core::db;
use titanokorys_core::router::{self, Ctx, Request};
use titanokorys_core::settings::Lang;

/// リポジトリの直下。
pub fn repo_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// 公開のテスト用 DB の SQL(tests/fixtures/pages_db.sql。作り方は tests/pages_fixture.rs)。
pub fn fixture_sql() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pages_db.sql")
}

/// Python 版で描けるときだけ、その python 実行ファイルを返す。
/// .venv/bin/python・python/webapp.py・private/tools/render_pages.py が揃っていることが条件
/// (GitHub の CI など、これが無い環境ではスナップショットとだけ比べる)。
pub fn python_bin() -> Option<PathBuf> {
    let root = repo_dir();
    let py = root.join(".venv/bin/python");
    let ready = py.exists() && root.join("python/webapp.py").exists() && root.join("private/tools/render_pages.py").exists();
    ready.then_some(py)
}

/// 描いた結果(状態コードと本文)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub status: u16,
    pub body: String,
}

/// 比べる前の整え方: 空白の連続を 1 つにし、タグの間の空白を消す(改行や字下げの違いは比べない)。
pub fn normalize(html: &str) -> String {
    let collapsed = regex::Regex::new(r"\s+").unwrap().replace_all(html, " ");
    regex::Regex::new(r"> <").unwrap().replace_all(&collapsed, "><").into_owned()
}

/// 違う位置の前後 200 文字(文字の境界に合わせる)を並べた説明。
pub fn describe_diff(want: &str, got: &str) -> String {
    let at = want.bytes().zip(got.bytes()).position(|(a, b)| a != b).unwrap_or(want.len().min(got.len()));
    format!("Python 版: …{}…\nRust 版:   …{}…", window(want, at), window(got, at))
}

fn window(s: &str, at: usize) -> &str {
    let mut start = at.saturating_sub(200);
    while !s.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = (at + 200).min(s.len());
    while !s.is_char_boundary(end) {
        end += 1;
    }
    &s[start..end]
}

/// Python 版と Rust 版の 1 件を比べる。違えば理由を返す。
pub fn check_same(url: &str, python: &Rendered, rust: &Rendered) -> Result<(), String> {
    if python.status != rust.status {
        let head: String = rust.body.chars().take(300).collect();
        return Err(format!("{url}: 状態コードが違う(Python {}、Rust {})\nRust 版の本文: {head}", python.status, rust.status));
    }
    let (want, got) = (normalize(&python.body), normalize(&rust.body));
    if want == got {
        return Ok(());
    }
    Err(format!("{url}: HTML が違う\n{}", describe_diff(&want, &got)))
}

/// DB の SQL から、一時フォルダに DB を作る(版は SQL の中で書いてある)。
pub fn build_db(dir: &Path) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join("wrc.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch(&fs::read_to_string(fixture_sql()).unwrap()).unwrap();
    path
}

/// Rust 版で URL を描く。db は v6 の DB(v5 なら db::connect が移行する)。
/// Tauri の殻でだけ出す要素(data-tauri-only。取り込みの案内など)は、Python 版に無いので取り除いてから返す。
pub fn render_rust(db_path: &Path, data_dir: &Path, urls: &[&str]) -> Vec<Rendered> {
    let con = db::connect(db_path).unwrap();
    let master = repo_dir().join("data");
    let ctx = Ctx { con: &con, data_dir, master_dir: &master, lang: Lang::Ja, import_status: None };
    urls.iter()
        .map(|url| {
            let res = router::handle(&ctx, &Request::get(url));
            let body = strip_tauri_only(&String::from_utf8_lossy(&res.body));
            Rendered { status: res.status, body }
        })
        .collect()
}

/// data-tauri-only の属性を付けた要素を、要素ごと消す(入れ子の同じ名前の要素も数える。空要素は開始タグだけ)。
/// 属性の値に '>' を含む要素は扱えない(テンプレートの中では使わない)。
pub fn strip_tauri_only(html: &str) -> String {
    const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];
    let tag = regex::Regex::new(r"<([A-Za-z][A-Za-z0-9]*)((?:\s[^>]*)?)>").unwrap();
    let mut out = String::with_capacity(html.len());
    let mut pos = 0;
    while let Some(m) = tag.captures_at(html, pos) {
        let whole = m.get(0).unwrap();
        out.push_str(&html[pos..whole.start()]);
        let name = m[1].to_ascii_lowercase();
        let marked = m[2].split_whitespace().any(|a| a == "data-tauri-only" || a.starts_with("data-tauri-only="));
        if !marked {
            out.push_str(whole.as_str());
            pos = whole.end();
            continue;
        }
        pos = if VOID.contains(&name.as_str()) || m[2].trim_end().ends_with('/') {
            whole.end()
        } else {
            end_of_element(html, whole.end(), &name)
        };
    }
    out.push_str(&html[pos..]);
    out
}

/// 開始タグの後(from)から、同じ名前の閉じタグまでの終わりの位置。閉じが無ければ最後まで。
fn end_of_element(html: &str, from: usize, name: &str) -> usize {
    // name は英数字だけ(strip_tauri_only の正規表現で決まる)なので、そのまま組み込んでよい
    let re = regex::Regex::new(&format!(r"(?i)<(/?){name}(?:\s[^>]*)?>")).unwrap();
    let mut depth = 1usize;
    for m in re.captures_iter(&html[from..]) {
        if &m[1] == "/" {
            depth -= 1;
            if depth == 0 {
                return from + m.get(0).unwrap().end();
            }
        } else if !m[0].ends_with("/>") {
            depth += 1;
        }
    }
    html.len()
}

/// Python 版で URL を描く(private/tools/render_pages.py を .venv の Python で呼ぶ)。
/// db は必ずコピーを渡すこと(Python の connect が表示用の定義を作り直すため)。
pub fn render_python(py: &Path, db_path: &Path, shot_dir: &Path, urls: &[&str], work: &Path) -> Vec<Rendered> {
    fs::create_dir_all(work).unwrap();
    let list = work.join("urls.txt");
    fs::write(&list, urls.join("\n")).unwrap();
    let out = work.join("python_out");
    let script = repo_dir().join("private/tools/render_pages.py");
    let status = Command::new(py)
        .arg(&script)
        .arg(db_path)
        .arg(&out)
        .arg(&list)
        .arg(shot_dir)
        .status()
        .expect("Python を起動できる");
    assert!(status.success(), "render_pages.py が失敗した: {status}");
    (0..urls.len())
        .map(|n| Rendered {
            status: fs::read_to_string(out.join(format!("{n}.status"))).unwrap().trim().parse().unwrap(),
            body: python_with_known_changes(&fs::read_to_string(out.join(format!("{n}.html"))).unwrap()),
        })
        .collect()
}

/// Python 版の走行が無いときの案内(古い wrc_log.py の文)。Rust 版では取り込みの画面を指す文に変えた
/// (2026-12-16。Python 版は残すので、古い文のまま)。答え合わせでは Python 版の出力だけこの文を読み替える。
const PY_EMPTY_RUNS: &str = "記録がありません。<code>.venv/bin/python wrc_log.py</code> でスクショを取り込んでください。";
const RUST_EMPTY_RUNS: &str = "記録がありません。メニューの「取り込み」で PS5 のスクショを取り込んでください。";

fn python_with_known_changes(html: &str) -> String {
    html.replace(PY_EMPTY_RUNS, RUST_EMPTY_RUNS)
}

/// スナップショット(Python と一致した Rust 版の出力)の場所。
pub fn snapshot_path(n: usize) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/pages/{n}.html"))
}
