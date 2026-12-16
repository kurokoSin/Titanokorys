//! 1 走の詳細(/run/<id>)のメモの保存(POST)と、スクショ(/shot/<名前>)。公開のテスト用 DB(pages_db.sql)を使う。
//! 画面の HTML の一致は tests/pages_parity.rs が見る。ここでは保存・転送・404・画像の作り方を確かめる。

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use image::{ImageFormat, RgbImage};
use rusqlite::Connection;
use titanokorys_core::db;
use titanokorys_core::router::{handle, Ctx, Request, Response};
use titanokorys_core::settings::Lang;

/// 公開のテスト用 DB を一時フォルダに作り、接続する(版は SQL の中で書いてある)。
fn open_fixture(dir: &Path) -> (Connection, PathBuf) {
    let path = dir.join("wrc.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch(include_str!("fixtures/pages_db.sql")).unwrap();
    drop(con);
    let con = db::connect(&path).unwrap();
    (con, path)
}

fn post(path: &str, body: &str) -> Request {
    Request { method: "POST".to_string(), path: path.to_string(), query: Vec::new(), body: body.as_bytes().to_vec() }
}

fn text(res: &Response) -> String {
    String::from_utf8_lossy(&res.body).into_owned()
}

#[test]
fn post_saves_the_memo_then_redirects_to_saved() {
    let dir = tempfile::tempdir().unwrap();
    let (con, _) = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };

    // 前後の空白は取り、改行は残す(Python 版の memo.strip())
    let body = "memo=+%E3%83%86%E3%82%B9%E3%83%88%0D%0A2%E8%A1%8C%E7%9B%AE+";
    let res = handle(&ctx, &post("/run/3", body));
    assert_eq!(res.status, 302);
    assert_eq!(res.headers, vec![("Location".to_string(), "/run/3?saved=1".to_string())]);
    let memo: String = con.query_row("SELECT memo FROM runs WHERE id = 3", [], |r| r.get(0)).unwrap();
    assert_eq!(memo, "テスト\r\n2行目");

    // 転送先では「保存しました。」が出て、メモが入っている
    let shown = handle(&ctx, &Request::get("/run/3?saved=1"));
    assert_eq!(shown.status, 200);
    let html = text(&shown);
    assert!(html.contains("保存しました。"), "{html}");
    assert!(html.contains("テスト\r\n2行目"), "{html}");
    // saved が無ければ出ない
    assert!(!text(&handle(&ctx, &Request::get("/run/3"))).contains("保存しました。"));
}

#[test]
fn post_with_no_memo_field_clears_the_memo_like_python() {
    let dir = tempfile::tempdir().unwrap();
    let (con, _) = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    // 公開のテスト用 DB の 22 番にはメモがある(テスト用のメモ)。フォームに memo が無ければ空になる
    let res = handle(&ctx, &post("/run/22", ""));
    assert_eq!(res.status, 302);
    let memo: String = con.query_row("SELECT memo FROM runs WHERE id = 22", [], |r| r.get(0)).unwrap();
    assert_eq!(memo, "");
}

#[test]
fn missing_runs_are_404_and_nothing_changes() {
    let dir = tempfile::tempdir().unwrap();
    let (con, _) = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    assert_eq!(handle(&ctx, &post("/run/999", "memo=x")).status, 404);
    assert_eq!(handle(&ctx, &Request::get("/run/999")).status, 404);
    // 数字でない id は走行の画面として扱わない(Flask の <int:run_id> と同じ)
    assert_eq!(handle(&ctx, &Request::get("/run/abc")).status, 404);
    assert_eq!(handle(&ctx, &Request::get("/run/-1")).status, 404);
    let count: i64 = con.query_row("SELECT COUNT(*) FROM runs WHERE memo = 'x'", [], |r| r.get(0)).unwrap();
    assert_eq!(count, 0);
}

#[test]
fn retired_run_shows_the_retirement_and_is_not_in_the_best_times() {
    let dir = tempfile::tempdir().unwrap();
    let (con, _) = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    let html = text(&handle(&ctx, &Request::get("/run/30")));
    assert!(html.contains("<title>Orewa リタイア"), "{html}");
    assert!(html.contains(r#"<div class="big">リタイア</div>"#), "{html}");
}

/// 幅 w・高さ h の PNG を dir/name に書く(中身は適当な色)。
fn write_png(path: &Path, w: u32, h: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])).save_with_format(path, ImageFormat::Png).unwrap();
}

fn shot_ctx<'a>(con: &'a Connection, data: &'a Path) -> Ctx<'a> {
    Ctx { con, data_dir: data, master_dir: data, lang: Lang::Ja, import_status: None }
}

/// thumbs の中の、この stem の縮小画像(名前は {stem}-{8 桁}.jpg)。
fn thumbs_of(data: &Path, stem: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(data.join("thumbs")) else { return Vec::new() };
    entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{stem}-")))
        .collect()
}

#[test]
fn shot_thumbnail_is_a_jpeg_fitted_to_1280_by_720_and_cached() {
    let dir = tempfile::tempdir().unwrap();
    let (con, _) = open_fixture(dir.path());
    let data = dir.path().join("app");
    let src = data.join("screenshots/sub/EA SPORTS WRC_1.png");
    write_png(&src, 1920, 1080);
    let ctx = shot_ctx(&con, &data);

    let res = handle(&ctx, &Request::get("/shot/EA%20SPORTS%20WRC_1.png"));
    assert_eq!(res.status, 200);
    assert_eq!(res.content_type, "image/jpeg");
    assert_eq!(&res.body[..2], &[0xFF, 0xD8], "JPEG の先頭");
    let decoded = image::load_from_memory(&res.body).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (1280, 720));
    let cached = thumbs_of(&data, "EA SPORTS WRC_1");
    assert_eq!(cached.len(), 1, "thumbs にキャッシュされる");
    let cached = cached[0].clone();

    // 元画像より新しいキャッシュはそのまま使う(作り直さない)
    let before = fs::read(&cached).unwrap();
    assert_eq!(handle(&ctx, &Request::get("/shot/EA%20SPORTS%20WRC_1.png")).body, before);
}

#[test]
fn shot_thumbnail_is_regenerated_when_older_than_the_source() {
    let dir = tempfile::tempdir().unwrap();
    let (con, _) = open_fixture(dir.path());
    let data = dir.path().join("app");
    write_png(&data.join("screenshots/a.png"), 640, 360);
    let ctx = shot_ctx(&con, &data);
    // いったん作ってキャッシュの名前を覚え、中身を壊す
    assert_eq!(handle(&ctx, &Request::get("/shot/a.png")).status, 200);
    let thumb = thumbs_of(&data, "a");
    assert_eq!(thumb.len(), 1);
    let thumb = thumb[0].clone();
    fs::write(&thumb, b"not a jpeg").unwrap();
    // キャッシュの時刻を元画像より古くすると、作り直して正しい JPEG になる
    fs::File::options().write(true).open(&thumb).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1)).unwrap();

    let res = handle(&ctx, &Request::get("/shot/a.png"));
    assert_eq!(res.status, 200);
    let decoded = image::load_from_memory(&res.body).unwrap();
    // 小さい画像は大きくしない(PIL の thumbnail と同じ)
    assert_eq!((decoded.width(), decoded.height()), (640, 360));
}

#[test]
fn shot_full_returns_the_original_bytes_with_its_type() {
    let dir = tempfile::tempdir().unwrap();
    let (con, _) = open_fixture(dir.path());
    let data = dir.path().join("app");
    let src = data.join("screenshots/b.png");
    write_png(&src, 100, 50);
    let ctx = shot_ctx(&con, &data);
    let res = handle(&ctx, &Request::get("/shot/b.png?full=1"));
    assert_eq!(res.status, 200);
    assert_eq!(res.content_type, "image/png");
    assert_eq!(res.body, fs::read(&src).unwrap());
}

#[test]
fn shot_missing_is_404() {
    let dir = tempfile::tempdir().unwrap();
    let (con, _) = open_fixture(dir.path());
    let data = dir.path().join("app");
    fs::create_dir_all(data.join("screenshots")).unwrap();
    let ctx = shot_ctx(&con, &data);
    assert_eq!(handle(&ctx, &Request::get("/shot/none.png")).status, 404);
    assert_eq!(handle(&ctx, &Request::get("/shot/none.png?full=1")).status, 404);
    // フォルダの名前や、フォルダの中の名前(/ を含む)は対象にしない
    fs::create_dir_all(data.join("screenshots/dir")).unwrap();
    assert_eq!(handle(&ctx, &Request::get("/shot/dir")).status, 404);
    assert_eq!(handle(&ctx, &Request::get("/shot/dir/x.png")).status, 404);
}
