//! 画面の振り分け(URL → HTML)。GUI(Tauri の app:// など)に依存しない。
//! 殻はここへ Request を渡し、返った Response をそのまま返すだけにする。答え合わせ(tests/pages_parity.rs)もここを使う。
//! 今は `/`(走行一覧)・`/stages`(ステージ別)・`/cars`(車種)・`/stage/<名前>`(ステージ)・
//! `/run/<id>`(1 走の詳細。POST はメモの保存)・`/shot/<名前>`(スクショ)・`/insights`(練習の分析)・
//! `/import`(取り込み画面。状態は Ctx の import_status で殻から受け取る)。

use std::path::Path;

use rusqlite::Connection;

use crate::import_state::ImportStatus;
use crate::settings::Lang;
use crate::web;

/// 受け取る要求。path と query は %XX を戻した後の値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// 要求を作る。url は `/stage/Orewa?car=SUBARU%20WRX` の形(殻が受け取った URI のパスとクエリ)。
    /// パスは %XX を戻し、クエリは %XX を戻して + を空白にする(フォームの書き方)。
    pub fn new(method: &str, url: &str, body: Vec<u8>) -> Self {
        let (path, query) = url.split_once('?').unwrap_or((url, ""));
        let query = query
            .split('&')
            .filter(|kv| !kv.is_empty())
            .map(|kv| {
                let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
                (percent_decode(k, true), percent_decode(v, true))
            })
            .collect();
        Request { method: method.to_ascii_uppercase(), path: percent_decode(path, false), query, body }
    }

    /// GET の要求(テストや内部の遷移用)。
    pub fn get(url: &str) -> Self {
        Self::new("GET", url, Vec::new())
    }
}

/// 返す応答。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    fn new(status: u16, content_type: &str, body: Vec<u8>) -> Self {
        Response { status, content_type: content_type.to_string(), headers: Vec::new(), body }
    }

    /// 200 の HTML。
    pub fn html(body: String) -> Self {
        Self::new(200, "text/html; charset=utf-8", body.into_bytes())
    }

    /// 文字だけの応答(エラーや 404)。
    pub fn text(status: u16, body: String) -> Self {
        Self::new(status, "text/plain; charset=utf-8", body.into_bytes())
    }

    /// 200 の画像などのバイト列(content_type は呼び出し側が決める)。
    pub fn bytes(content_type: &str, body: Vec<u8>) -> Self {
        Self::new(200, content_type, body)
    }

    /// 302 の転送(Location を付ける)。Flask の redirect と同じく、本文は空にする。
    pub fn redirect(location: &str) -> Self {
        let mut res = Self::new(302, "text/html; charset=utf-8", Vec::new());
        res.headers.push(("Location".to_string(), location.to_string()));
        res
    }

    /// 転送(3xx)を、行き先へ移る 200 の小さな HTML に置き換える(それ以外はそのまま)。
    /// Linux の WebKitGTK は、アプリ独自の URI スキーム(app://)の応答の転送をたどらず、空の画面のまま止まる。
    /// そのため殻は転送を HTML で行う。location.replace で移るので、履歴に中継のページは残らない。
    pub fn redirect_as_page(self) -> Self {
        if !(300..400).contains(&self.status) {
            return self;
        }
        let Some((_, location)) = self.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("Location")) else {
            return self;
        };
        let href = crate::web::escape_html(location);
        let body = format!(
            "<!doctype html><meta charset=\"utf-8\"><meta http-equiv=\"refresh\" content=\"0; url={href}\">\
             <a id=\"go\" href=\"{href}\">{href}</a><script>location.replace(document.getElementById(\"go\").getAttribute(\"href\"))</script>"
        );
        Self::html(body)
    }
}

/// 画面を描くのに要るもの。
pub struct Ctx<'a> {
    pub con: &'a Connection,
    /// アプリのデータ(screenshots/ など)
    pub data_dir: &'a Path,
    /// マスタの CSV(stages.csv など)のフォルダ
    pub master_dir: &'a Path,
    pub lang: Lang,
    /// 取り込み画面の状態(殻が作る。None なら「フォルダを選んでいない」状態で描く)
    pub import_status: Option<&'a ImportStatus>,
}

/// POST の本文の上限(バイト)。これを超える本文は 413 で断る。
pub const MAX_BODY: usize = 64 * 1024;

/// 要求を画面に振り分ける。GET と POST だけを受け、ほかは 405。
pub fn handle(ctx: &Ctx, req: &Request) -> Response {
    if req.method != "GET" && req.method != "POST" {
        let mut res = Response::text(405, "Method Not Allowed".to_string());
        res.headers.push(("Allow".to_string(), "GET, POST".to_string()));
        return res;
    }
    if req.method == "POST" && req.body.len() > MAX_BODY {
        return Response::text(413, "Payload Too Large".to_string());
    }
    if let Some(run_id) = req.path.strip_prefix("/run/").and_then(parse_id) {
        return run_route(ctx, req, run_id);
    }
    if let Some(name) = req.path.strip_prefix("/shot/").filter(|n| !n.is_empty()) {
        return web::shot::respond(ctx, req, name);
    }
    let page = match req.path.as_str() {
        "/" => web::index::page(ctx, req),
        "/stages" => web::stages::page(ctx, req),
        "/cars" => web::cars::page(ctx, req),
        "/insights" => web::insights::page(ctx, req),
        "/import" => web::import::page(ctx, req),
        path => match path.strip_prefix("/stage/") {
            Some(stage) if !stage.is_empty() => match web::stage::page(ctx, req, stage) {
                Ok(Some(body)) => return Response::html(body),
                Ok(None) => return Response::text(404, "Not Found".to_string()),
                Err(e) => return internal_error(ctx.lang, &e),
            },
            _ => return Response::text(404, "Not Found".to_string()),
        },
    };
    match page {
        Ok(body) => Response::html(body),
        Err(e) => internal_error(ctx.lang, &e),
    }
}

/// 500 の応答。画面には詳しい説明を出さず、標準エラーに出す(ログで見る)。
pub(crate) fn internal_error(lang: Lang, e: &anyhow::Error) -> Response {
    eprintln!("内部のエラー: {e:#}");
    Response::text(500, crate::i18n::shared().t(lang, "err-internal", &[]))
}

/// 1 走の画面: GET は詳細、POST はメモを保存して /run/<id>?saved=1 へ転送する(Python 版の run_page)。
fn run_route(ctx: &Ctx, req: &Request, run_id: i64) -> Response {
    if req.method == "POST" {
        return match web::run::save_memo(ctx, req, run_id) {
            Ok(true) => Response::redirect(&format!("{}?saved=1", web::run_url(run_id))),
            Ok(false) => Response::text(404, "Not Found".to_string()),
            Err(e) => internal_error(ctx.lang, &e),
        };
    }
    match web::run::page(ctx, req, run_id) {
        Ok(Some(body)) => Response::html(body),
        Ok(None) => Response::text(404, "Not Found".to_string()),
        Err(e) => internal_error(ctx.lang, &e),
    }
}

/// /lang/<code>?back=<戻る先> の解釈(殻が言語を保存してから戻すために使う)。code は ja か en。
/// 戻る先は、この殻の中のパス(/ で始まり、// や /\ で始まらず、印字できる ASCII だけ)のときだけ使い、
/// それ以外は "/" にする(外のサイトへ飛ばさない)。戻り値は Location にそのまま使える形(%XX を戻したもの)。
/// back の値は web の back_param が作る(%XX で包んだ今の URL)。
pub fn lang_switch(url: &str) -> Option<(Lang, String)> {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let lang = crate::i18n::from_code(path.strip_prefix("/lang/")?)?;
    let back = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("back="))
        .map(|raw| percent_decode(raw, false))
        .filter(|back| is_local_path(back))
        .unwrap_or_else(|| "/".to_string());
    Some((lang, back))
}

/// この殻の中のパスか(外のサイトを指さない形か)。
fn is_local_path(path: &str) -> bool {
    path.starts_with('/') && !path.starts_with("//") && !path.starts_with("/\\") && path.bytes().all(|b| b.is_ascii_graphic())
}

/// URL の数字の部分を走行の id にする(Flask の <int:run_id>。数字だけを受け、負の数や空は受けない)。
fn parse_id(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// フォーム(application/x-www-form-urlencoded)の同じ名前の最初の値(Flask の request.form.get)。
pub fn form_value(body: &[u8], key: &str) -> Option<String> {
    let text = String::from_utf8_lossy(body);
    text.split('&').filter(|kv| !kv.is_empty()).find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        (percent_decode(k, true) == key).then(|| percent_decode(v, true))
    })
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// %XX を戻す(不正な %XX はそのまま残す)。plus_is_space なら + を空白にする。
fn percent_decode(s: &str, plus_is_space: bool) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'+' && plus_is_space {
            out.push(b' ');
            i += 1;
        } else if b == b'%' && i + 2 < bytes.len() {
            match (hex_digit(bytes[i + 1]), hex_digit(bytes[i + 2])) {
                (Some(hi), Some(lo)) => {
                    out.push(hi * 16 + lo);
                    i += 3;
                }
                _ => {
                    out.push(b);
                    i += 1;
                }
            }
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn get_splits_path_and_query_and_decodes_both() {
        let req = Request::get("/stage/Rouské?car=SUBARU%20WRX&q=a+b&flag");
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/stage/Rouské");
        assert_eq!(
            req.query,
            vec![
                ("car".to_string(), "SUBARU WRX".to_string()),
                ("q".to_string(), "a b".to_string()),
                ("flag".to_string(), String::new()),
            ]
        );
    }

    #[test]
    fn get_decodes_utf8_and_keeps_plus_in_path() {
        let req = Request::get("/stage/%E3%82%AA%E3%83%AC%E3%83%AF+x?q=%E3%82%AA");
        assert_eq!(req.path, "/stage/オレワ+x");
        assert_eq!(req.query, vec![("q".to_string(), "オ".to_string())]);
    }

    #[test]
    fn form_values_take_the_first_and_decode_plus() {
        let body = b"memo=a+b%0D%0Ac&memo=second&x=1";
        assert_eq!(form_value(body, "memo").as_deref(), Some("a b\r\nc"));
        assert_eq!(form_value(body, "none"), None);
        assert_eq!(form_value(b"", "memo"), None);
        assert_eq!(parse_id("22"), Some(22));
        assert_eq!(parse_id(""), None);
        assert_eq!(parse_id("-1"), None);
        assert_eq!(parse_id("2x"), None);
    }

    #[test]
    fn invalid_percent_escapes_are_kept() {
        assert_eq!(Request::get("/a%zz%4").path, "/a%zz%4");
    }

    #[test]
    fn a_redirect_becomes_a_page_that_moves_on() {
        let page = Response::redirect("/run/3?saved=1&x=\"<").redirect_as_page();
        assert_eq!(page.status, 200);
        assert!(page.headers.is_empty());
        let body = String::from_utf8(page.body).unwrap();
        assert!(body.contains("content=\"0; url=/run/3?saved=1&amp;x=&#34;&lt;\""), "{body}");
        assert!(body.contains("location.replace("), "{body}");
        // 転送でない応答は変えない
        let html = Response::html("x".into()).redirect_as_page();
        assert_eq!((html.status, html.body), (200, b"x".to_vec()));
    }

    #[test]
    fn lang_switch_goes_back_to_a_local_page_only() {
        // 戻る先は web の back_param と同じ作り方(%XX で包む)。戻すと、もとの URL に戻る
        let (lang, back) = lang_switch("/lang/en?back=%2Fstage%2FRousk%25C3%25A9%3Fcar%3DToyota%2BGR%2520Yaris").unwrap();
        assert_eq!(lang, Lang::En);
        assert_eq!(back, "/stage/Rousk%C3%A9?car=Toyota+GR%20Yaris");
        assert_eq!(lang_switch("/lang/ja").unwrap(), (Lang::Ja, "/".to_string()));
        // 外のサイト・改行・空白・非 ASCII は "/" に戻す
        for bad in ["//evil.example", "/\\evil.example", "http%3A%2F%2Fevil.example", "%2F%2Fevil", "%2F%0D%0Ax", "%2Fa%20b", "%2F%C3%A9"] {
            let url = format!("/lang/ja?back={bad}");
            assert_eq!(lang_switch(&url).unwrap().1, "/", "{url}");
        }
        // 知らない言語は None(殻は何もしない)
        assert_eq!(lang_switch("/lang/fr?back=%2F"), None);
        assert_eq!(lang_switch("/lang/?back=%2F"), None);
    }

    #[test]
    fn runs_page_is_served_and_unknown_paths_are_404() {
        let dir = tempfile::tempdir().unwrap();
        let con = db::connect(&dir.path().join("wrc.db")).unwrap();
        let ctx = Ctx { con: &con, data_dir: dir.path(), master_dir: dir.path(), lang: Lang::Ja, import_status: None };

        let home = handle(&ctx, &Request::get("/"));
        assert_eq!(home.status, 200);
        assert_eq!(home.content_type, "text/html; charset=utf-8");
        let body = String::from_utf8(home.body).unwrap();
        assert!(body.contains("<h1>走行一覧</h1>"), "{body}");
        assert!(body.contains("記録がありません"), "{body}");

        let missing = handle(&ctx, &Request::get("/no-such-page"));
        assert_eq!(missing.status, 404);
    }
}
