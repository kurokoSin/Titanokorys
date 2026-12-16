//! 画面の頑丈さと安全性: limit の範囲、onclick の引用符、スクショのリンク、縮小画像の名前、405/413、500 の文面。
//! 公開のテスト用 DB(pages_db.sql)を一時フォルダに作って、router::handle で確かめる。

use std::fs;
use std::path::Path;

use image::{ImageFormat, RgbImage};
use rusqlite::Connection;
use titanokorys_core::db;
use titanokorys_core::router::{handle, Ctx, Request, Response};
use titanokorys_core::settings::Lang;

/// 公開のテスト用 DB を一時フォルダに作り、接続する。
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

/// HTML の data-href="…" の中身(属性の値のまま。HTML の実体参照は戻さない)を全部集める。
fn data_href_values(html: &str) -> Vec<String> {
    const OPEN: &str = "data-href=\"";
    html.match_indices(OPEN)
        .map(|(at, _)| {
            let rest = &html[at + OPEN.len()..];
            rest.split('"').next().unwrap().to_string()
        })
        .collect()
}

/// 属性の値の実体参照(&#39; など。テンプレートの自動エスケープが出すもの)を戻す。
fn unescape_attr(s: &str) -> String {
    s.replace("&#39;", "'").replace("&#34;", "\"").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">")
}

/// 「さらに 50 件」のリンクの limit の値。リンクが無ければ None。
fn more_limit(html: &str) -> Option<String> {
    let at = html.find("さらに 50 件")?;
    let before = &html[..at];
    let href = &before[before.rfind("href=\"")? + "href=\"".len()..];
    let url = href.split('"').next()?;
    let query = url.split_once('?')?.1;
    let value = query.split('&').find_map(|kv| kv.strip_prefix("limit="))?;
    Some(value.to_string())
}

// ---- 1. limit の範囲 ----

#[test]
fn huge_limit_does_not_overflow_and_is_clamped() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };

    let res = handle(&ctx, &Request::get("/?limit=9223372036854775807"));
    assert_eq!(res.status, 200, "{}", text(&res));
    // 件数より大きい限度では「さらに」は出ない。出るなら限度は妥当な範囲に収まっている
    if let Some(v) = more_limit(&text(&res)) {
        let n: i64 = v.parse().unwrap();
        assert!((-1_000_000..=1_000_000).contains(&n), "limit={n}");
    }

    let res = handle(&ctx, &Request::get("/?limit=-9223372036854775808"));
    assert_eq!(res.status, 200, "{}", text(&res));
    let html = text(&res);
    // 負の大きな値では「さらに」が出る。その URL の limit も妥当な範囲に収まる
    let v = more_limit(&html).expect("負の限度では「さらに」が出る");
    let n: i64 = v.parse().unwrap();
    assert!((-1_000_000..=1_000_000).contains(&n), "limit={n}");
}

// ---- 2. onclick の引用符 ----

#[test]
fn stage_name_with_quote_is_only_in_a_data_href_and_resolves() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    let name = "O'x');alert(1);//";
    con.execute("UPDATE stages SET name = ?1 WHERE id = (SELECT stage_id FROM runs WHERE id = 3)", [name]).unwrap();

    let html = text(&handle(&ctx, &Request::get("/stages")));
    // JS の文字列に URL を入れる書き方は、どこにも残らない(URL は data-href の属性だけ)
    assert!(!html.contains("location.href='"), "JS の文字列の URL が残っている");
    assert!(html.contains("onclick=\"location.href=this.dataset.href\""), "{html}");
    let hostile: Vec<String> = data_href_values(&html).into_iter().filter(|u| u.contains("alert")).collect();
    assert_eq!(hostile.len(), 1, "{html}");
    // 属性の中では ' は実体参照で、戻すと元の URL になる
    assert!(!hostile[0].contains('\''), "属性の値に生の ' がある: {}", hostile[0]);
    let url = unescape_attr(&hostile[0]);
    assert_eq!(url, "/stage/O'x');alert(1);//");

    // data-href の URL をたどると、そのステージの画面になる
    let res = handle(&ctx, &Request::get(&url));
    assert_eq!(res.status, 200, "{url}");
    assert!(text(&res).contains("alert(1);//"), "ステージの画面が出ていない");
}

// ---- 3. スクショのリンク(シンボリックリンク) ----

#[cfg(unix)]
#[test]
fn symlink_to_a_file_outside_the_screenshots_is_404() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    let shots = dir.path().join("screenshots").join("WRC");
    fs::create_dir_all(&shots).unwrap();
    let outside = dir.path().join("secret.png");
    fs::write(&outside, b"not a screenshot").unwrap();
    symlink(&outside, shots.join("link.png")).unwrap();

    assert_eq!(handle(&ctx, &Request::get("/shot/link.png?full=1")).status, 404);
    assert_eq!(handle(&ctx, &Request::get("/shot/link.png")).status, 404);
}

#[cfg(unix)]
#[test]
fn symlink_inside_the_screenshots_is_404_too_and_regular_files_still_load() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    let shots = dir.path().join("screenshots").join("WRC");
    fs::create_dir_all(&shots).unwrap();
    let real = shots.join("real.png");
    fs::write(&real, b"pretend png").unwrap();
    symlink(&real, shots.join("alias.png")).unwrap();

    let ok = handle(&ctx, &Request::get("/shot/real.png?full=1"));
    assert_eq!(ok.status, 200);
    assert_eq!(ok.body, b"pretend png");
    assert_eq!(handle(&ctx, &Request::get("/shot/alias.png?full=1")).status, 404);
}

// ---- 4. 縮小画像の名前 ----

fn save_png(path: &Path, rgb: [u8; 3]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let img = RgbImage::from_pixel(8, 8, image::Rgb(rgb));
    img.save_with_format(path, ImageFormat::Png).unwrap();
}

fn save_jpeg(path: &Path, rgb: [u8; 3]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let img = RgbImage::from_pixel(8, 8, image::Rgb(rgb));
    img.save_with_format(path, ImageFormat::Jpeg).unwrap();
}

#[test]
fn same_stem_in_different_folders_gets_different_thumbnails() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    let shots = dir.path().join("screenshots");
    // 同じ stem の別のファイル(拡張子は違う)。URL からは両方を別々に指せる
    save_png(&shots.join("a").join("x.png"), [255, 0, 0]);
    save_jpeg(&shots.join("b").join("x.jpg"), [0, 0, 255]);

    let first = handle(&ctx, &Request::get("/shot/x.png"));
    let second = handle(&ctx, &Request::get("/shot/x.jpg"));
    assert_eq!(first.status, 200);
    assert_eq!(second.status, 200);
    assert_ne!(first.body, second.body, "別のファイルが同じ縮小画像を返している");

    let mut thumbs: Vec<String> = fs::read_dir(dir.path().join("thumbs"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    thumbs.sort();
    assert_eq!(thumbs.len(), 2, "{thumbs:?}");
    for name in &thumbs {
        // {stem}-{8 桁の 16 進}.jpg
        let hash = name.strip_prefix("x-").and_then(|s| s.strip_suffix(".jpg")).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(hash.len(), 8, "{name}");
        assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()), "{name}");
    }
}

// ---- 5. メソッドと本文の大きさ ----

#[test]
fn other_methods_are_405_with_allow() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    for method in ["PUT", "DELETE", "PATCH", "HEAD", "OPTIONS"] {
        for url in ["/", "/run/3", "/stages", "/shot/none.png"] {
            let res = handle(&ctx, &Request::new(method, url, Vec::new()));
            assert_eq!(res.status, 405, "{method} {url}");
            assert!(res.headers.contains(&("Allow".to_string(), "GET, POST".to_string())), "{method} {url}");
        }
    }
    // GET と POST は今まで通り(POST は /run/<id> のメモの保存)
    assert_eq!(handle(&ctx, &Request::get("/")).status, 200);
    assert_eq!(handle(&ctx, &Request::new("POST", "/run/3", b"memo=x".to_vec())).status, 302);
}

#[test]
fn post_body_over_64_kib_is_413_and_exactly_64_kib_is_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    let too_big = vec![b'a'; 64 * 1024 + 1];
    assert_eq!(handle(&ctx, &Request::new("POST", "/run/3", too_big)).status, 413);

    let exact = format!("memo={}", "a".repeat(64 * 1024 - 5));
    assert_eq!(exact.len(), 64 * 1024);
    assert_eq!(handle(&ctx, &Request::new("POST", "/run/3", exact.into_bytes())).status, 302);
}

// ---- 6. 500 の文面 ----

#[test]
fn internal_errors_show_a_generic_message_not_the_detail() {
    let dir = tempfile::tempdir().unwrap();
    let con = open_fixture(dir.path());
    let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };
    // 一覧などが読む View を壊す(問い合わせが失敗して 500 になる)
    con.execute_batch("DROP VIEW v_runs;").unwrap();

    for url in ["/", "/stages", "/stage/Vellavere"] {
        let res = handle(&ctx, &Request::get(url));
        assert_eq!(res.status, 500, "{url}");
        let body = text(&res);
        assert_eq!(body, "内部のエラーが起きました", "{url}");
        assert!(!body.contains("v_runs") && !body.contains("no such"), "{url}: {body}");
    }
}
