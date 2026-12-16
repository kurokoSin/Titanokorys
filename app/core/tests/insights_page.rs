//! 練習の分析(/insights)の画面と、元データの目印(insights::data_key)。公開のテスト用 DB(pages_db.sql)を使う。
//! 中身の数字は作者の実データで tests/pages_parity_real.rs が確かめる(ここでは形と目印だけ)。

use std::path::Path;

use rusqlite::Connection;
use titanokorys_core::db;
use titanokorys_core::insights::data_key;
use titanokorys_core::router::{handle, Ctx, Request};
use titanokorys_core::settings::Lang;

fn open_fixture(dir: &Path) -> Connection {
    let path = dir.join("wrc.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch(include_str!("fixtures/pages_db.sql")).unwrap();
    drop(con);
    db::connect(&path).unwrap()
}

#[test]
fn insights_page_has_the_five_sections_and_the_title() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    let res = handle(&ctx, &Request::get("/insights"));
    assert_eq!(res.status, 200);
    let html = String::from_utf8(res.body).unwrap();
    assert!(html.contains("<h1>練習の分析</h1>"), "{html}");
    for id in ["weak", "drill", "priority", "learning", "tod"] {
        assert!(html.contains(&format!("id=\"{id}\"")), "{id} の節が無い");
    }
    // 公開のテスト用 DB では全区間そろいの組が少ないので、弱点はまだ言い切らない
    assert!(html.contains("区間の数がまだ足りません") || html.contains("はっきりした弱点はまだ見えません"), "{html}");
    // 見込みの一覧は、走ったことのないステージも入る(ペースノートのあるステージ)
    assert!(html.contains("未走行"), "{html}");
}

#[test]
fn data_key_changes_when_the_runs_change_but_not_for_a_memo() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let before = data_key(&con).unwrap();
    assert_eq!(before, data_key(&con).unwrap(), "同じ DB なら同じ目印");
    con.execute("UPDATE runs SET memo = 'メモだけ' WHERE id = 3", []).unwrap();
    assert_eq!(before, data_key(&con).unwrap(), "メモは分析に使わないので目印も変えない");
    con.execute("UPDATE runs SET stale = 1 WHERE id = 3", []).unwrap();
    assert_ne!(before, data_key(&con).unwrap(), "走行が変わると目印も変わる");
}
