//! ペースノートが無いときの案内の 1 行(Tauri の殻でだけ出す。data-tauri-only)。
//! ステージ画面の区間分析の先頭と、練習の分析の「弱点の傾向」の先頭に、ペースノートが 1 件も無いときだけ出る。
//! 公開のテスト用 DB(pages_db.sql)を使う。答え合わせでは strip_tauri_only で消してから比べる。
use std::path::Path;

use rusqlite::Connection;
use titanokorys_core::db;
use titanokorys_core::router::{handle, Ctx, Request};
use titanokorys_core::settings::Lang;

// 答え合わせと同じ除去の処理を使う
#[path = "common/pages.rs"]
mod pages;
use pages::strip_tauri_only;

const HINT: &str = "ペースノートを取り込むと、区間の帯と弱点の分析が出ます";

fn open_fixture(dir: &Path) -> Connection {
    let path = dir.join("wrc.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch(include_str!("fixtures/pages_db.sql")).unwrap();
    drop(con);
    db::connect(&path).unwrap()
}

fn get(con: &Connection, dir: &Path, url: &str) -> String {
    let ctx = Ctx { con, data_dir: dir, master_dir: dir, lang: Lang::Ja, import_status: None };
    let res = handle(&ctx, &Request::get(url));
    assert_eq!(res.status, 200, "{url}");
    String::from_utf8(res.body).unwrap()
}

/// 案内の 1 行(data-tauri-only の p)を、文字列のまま取り出す。無ければ None。
fn hint_line(html: &str) -> Option<&str> {
    let start = html.find(HINT)?;
    let open = html[..start].rfind("<p ")?;
    let end = start + html[start..].find("</p>")? + "</p>".len();
    Some(&html[open..end])
}

#[test]
fn the_stage_page_shows_the_hint_only_when_no_pacenotes_are_stored() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let with = get(&con, dir.path(), "/stage/Vellavere");
    assert!(!with.contains(HINT), "ペースノートがあるなら案内は出さない");

    con.execute_batch("DELETE FROM pacenotes").unwrap();
    let without = get(&con, dir.path(), "/stage/Vellavere");
    let line = hint_line(&without).unwrap_or_else(|| panic!("案内が無い: {without}"));
    assert!(line.contains(r#"data-tauri-only"#), "{line}");
    assert!(line.contains(r#"<a href="/import">取り込み</a>"#), "{line}");
    // 区間分析のタブの中にある(帯の図の上)
    let tab = without.find(r#"id="tab-sections""#).expect("区間分析のタブ");
    assert!(without.find(HINT).unwrap() > tab, "タブの先頭より後ろ");
}

#[test]
fn the_insights_page_shows_the_hint_above_the_weak_section_only_without_pacenotes() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let with = get(&con, dir.path(), "/insights");
    assert!(!with.contains(HINT), "ペースノートがあるなら案内は出さない");

    con.execute_batch("DELETE FROM pacenotes").unwrap();
    let without = get(&con, dir.path(), "/insights");
    let line = hint_line(&without).unwrap_or_else(|| panic!("案内が無い: {without}"));
    assert!(line.contains("data-tauri-only"), "{line}");
    let weak = without.find(r#"id="weak""#).expect("弱点の傾向の節");
    let drill = without.find(r#"id="drill""#).expect("弱点を鍛えるステージの節");
    let at = without.find(HINT).unwrap();
    assert!(weak < at && at < drill, "弱点の傾向の節の先頭にある");
}

#[test]
fn stripping_the_tauri_only_lines_leaves_the_page_as_it_was_without_the_hint() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    con.execute_batch("DELETE FROM pacenotes").unwrap();
    for url in ["/stage/Vellavere", "/insights"] {
        let html = get(&con, dir.path(), url);
        let line = hint_line(&html).expect("案内");
        let stripped = strip_tauri_only(&html);
        assert!(!stripped.contains(HINT), "{url}: 答え合わせの前に消えている");
        // 案内の行を先に消しても、除去の結果は同じ(案内の行だけが除去の対象として別扱いされていない)
        assert_eq!(stripped, strip_tauri_only(&html.replacen(line, "", 1)), "{url}");
    }
}
