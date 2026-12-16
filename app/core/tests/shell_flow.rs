//! 殻(Tauri の app://)が通る道を、GUI なしで辿る: 一覧 → ステージ → 1 走 → メモの保存 → 転送先 → スクショ → 準備中の画面。
//! 殻の handle と同じく、router::handle に要求を渡して応答の状態・見出し・本文を確かめる。公開のテスト用 DB を使う。

use std::fs;
use std::path::Path;

use image::{ImageFormat, RgbImage};
use rusqlite::Connection;
use titanokorys_core::db;
use titanokorys_core::router::{handle, Ctx, Request, Response};
use titanokorys_core::settings::Lang;

/// 公開のテスト用 DB を一時フォルダに作り、接続する(版は SQL の中で書いてある)。
fn open_fixture(dir: &Path) -> Connection {
    let path = dir.join("wrc.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch(include_str!("fixtures/pages_db.sql")).unwrap();
    drop(con);
    db::connect(&path).unwrap()
}

fn text(res: &Response) -> String {
    String::from_utf8_lossy(&res.body).into_owned()
}

/// 本文の中で prefix で始まる href の値(たとえば "/stage/" → "/stage/Orewa")。
fn first_href(html: &str, prefix: &str) -> Option<String> {
    let start = html.find(&format!("href=\"{prefix}"))? + "href=\"".len();
    let end = html[start..].find('"')? + start;
    Some(html[start..end].to_string())
}

#[test]
fn shell_sequence_list_stage_run_memo_shot_and_import() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let shots = dir.path().join("screenshots");
    fs::create_dir_all(&shots).unwrap();
    RgbImage::new(64, 36).save_with_format(shots.join("EA SPORTS WRC_flow.png"), ImageFormat::Png).unwrap();
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };

    // 1. 走行一覧(/)。そこからステージ・1 走へのリンクを辿る
    let home = handle(&ctx, &Request::get("/"));
    assert_eq!(home.status, 200);
    let home_html = text(&home);
    let stage_url = first_href(&home_html, "/stage/").expect("走行一覧にステージへのリンク");
    let run_url = first_href(&home_html, "/run/").expect("走行一覧に 1 走へのリンク");

    // 2. ステージ(/stage/...)
    let stage = handle(&ctx, &Request::get(&stage_url));
    assert_eq!(stage.status, 200, "{stage_url}");

    // 3. 1 走の詳細
    let run = handle(&ctx, &Request::get(&run_url));
    assert_eq!(run.status, 200, "{run_url}");
    let run_id: i64 = run_url.trim_start_matches("/run/").parse().expect("1 走の id は数字");

    // 4. メモを保存(POST)→ 302 で /run/<id>?saved=1 へ
    let body = "memo=%E6%AE%B5%E5%8F%96%E3%82%8A".as_bytes().to_vec();
    let saved = handle(&ctx, &Request::new("POST", &run_url, body));
    assert_eq!(saved.status, 302);
    assert_eq!(saved.headers, vec![("Location".to_string(), format!("/run/{run_id}?saved=1"))]);

    // 5. 転送先で「保存しました。」とメモが出る
    let shown = handle(&ctx, &Request::get(&format!("/run/{run_id}?saved=1")));
    assert_eq!(shown.status, 200);
    let shown_html = text(&shown);
    assert!(shown_html.contains("保存しました。"), "{shown_html}");
    assert!(shown_html.contains("段取り"), "{shown_html}");

    // 6. スクショ(縮小の JPEG)。殻は Content-Type をそのまま返す
    let shot = handle(&ctx, &Request::get("/shot/EA%20SPORTS%20WRC_flow.png"));
    assert_eq!(shot.status, 200);
    assert_eq!(shot.content_type, "image/jpeg");
    assert!(shot.body.starts_with(&[0xFF, 0xD8]), "JPEG の先頭");

    // 7. 取り込みの画面(殻が状態を渡さないので、フォルダを選んでいない状態)と、残りの一覧の画面
    let import = handle(&ctx, &Request::get("/import"));
    assert_eq!(import.status, 200);
    assert!(text(&import).contains("フォルダを選ぶ"), "{}", text(&import));
    for url in ["/stages", "/cars", "/insights"] {
        assert_eq!(handle(&ctx, &Request::get(url)).status, 200, "{url}");
    }
    assert_eq!(handle(&ctx, &Request::get("/no-such-page")).status, 404);
}
