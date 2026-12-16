// Windows のリリース版でコンソールの窓を出さない
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod import;
mod log;

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::http::{HeaderName, HeaderValue, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_opener::OpenerExt;
use titanokorys_core::i18n::{self, Tr};
use titanokorys_core::import_state::ImportStatus;
use titanokorys_core::notice::Notice;
use titanokorys_core::router::{self, Ctx};
use titanokorys_core::{db, master, settings::Settings};

/// 画面の安全設定(CSP)。ページは app: の URI スキームでこの殻が返すので、HTML の応答に付ける。
/// ページは同じファイルの中の <script>・<style> と data: の画像を使う。通信は Tauri の ipc だけ。
/// tauri.conf.json の app.security.csp にも同じ文を書いてある(Tauri の配る画面に効く)。
/// 'unsafe-inline' は、画面の <script>・<style> を HTML の中に直接書いているため(nonce や外部ファイルにはしていない)。
/// インラインの JS を許すので、XSS を防ぐのは HTML への差し込みを必ずエスケープすること(テンプレートの自動エスケープ、
/// 画面の JS が文字を HTML として差し込まないこと)。CSP は外への通信を止める保険で、差し込みの防御そのものではない。
const CSP: &str = "default-src 'self' app: http://app.localhost; img-src 'self' app: http://app.localhost data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost";

struct AppState {
    con: Mutex<rusqlite::Connection>,
    data_dir: PathBuf,
    master_dir: PathBuf,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    import: import::Import,
}

/// 同梱のマスタの場所: 開発中はリポジトリの data/、配布版は resources の data/。
fn master_dir(app: &tauri::App) -> PathBuf {
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    if cfg!(debug_assertions) && dev.exists() {
        return dev;
    }
    app.path().resource_dir().expect("resource dir").join("data")
}

/// 殻の要求を core の router に渡し、応答をそのまま返す(画面の振り分けは core が持つ)。
fn handle(app: &AppHandle, req: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let state = app.state::<AppState>();
    let (parts, body) = req.into_parts();
    let path = parts.uri.path();
    if path.starts_with("/lang/") {
        // 言語を設定に保存して、言語を切り替える前の画面へ戻す(戻る先は router::lang_switch が確かめる)
        let url = parts.uri.path_and_query().map_or(path, |pq| pq.as_str());
        let Some((lang, back)) = router::lang_switch(url) else {
            return to_http(router::Response::redirect("/"));
        };
        let mut s = state.settings.lock().unwrap_or_else(|e| e.into_inner());
        s.lang = Some(lang);
        if let Err(e) = s.save(&state.settings_path) {
            eprintln!("設定を保存できませんでした: {e:#}");
        }
        return to_http(router::Response::redirect(&back));
    }
    let lang = state.settings.lock().unwrap_or_else(|e| e.into_inner()).lang.unwrap_or_else(i18n::default_lang);
    // 取り込みの画面は、開くたびに状態を今の値にし、自動検知がオンなら数え直す
    let import_status: Option<ImportStatus> = (path == "/import").then(|| {
        import::on_page_open(app);
        state.import.snapshot()
    });
    let con = state.con.lock().unwrap_or_else(|e| e.into_inner());
    let url = match parts.uri.query() {
        Some(query) => format!("{path}?{query}"),
        None => path.to_string(),
    };
    let ctx = Ctx {
        con: &con,
        data_dir: &state.data_dir,
        master_dir: &state.master_dir,
        lang,
        import_status: import_status.as_ref(),
    };
    let req = router::Request::new(parts.method.as_str(), &url, body);
    to_http(router::handle(&ctx, &req))
}

/// core の応答を Tauri の応答にする(状態・Content-Type などの見出しをそのまま渡す。転送は HTML のページにする)。
fn to_http(res: router::Response) -> Response<Vec<u8>> {
    // WebKitGTK は app:// の転送をたどらないので、転送は HTML のページにして返す
    let res = res.redirect_as_page();
    let mut out = Response::new(res.body);
    *out.status_mut() = StatusCode::from_u16(res.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let is_html = res.content_type.starts_with("text/html");
    let content_type = ("Content-Type".to_string(), res.content_type);
    let csp = is_html.then(|| ("Content-Security-Policy".to_string(), CSP.to_string()));
    for (name, value) in std::iter::once(content_type).chain(csp).chain(res.headers) {
        match (HeaderName::from_bytes(name.as_bytes()), HeaderValue::from_str(&value)) {
            (Ok(n), Ok(v)) => {
                out.headers_mut().append(n, v);
            }
            _ => eprintln!("応答の見出しを付けられませんでした: {name}"),
        }
    }
    out
}

/// 起動の本体。失敗は setup が知らせて止める。
fn start(app: &mut tauri::App) -> anyhow::Result<()> {
    let data_dir = app.path().app_data_dir()?;
    let con = db::connect(&data_dir.join(import::DB_FILE))?;
    master::sync(&con, &master::MasterFiles::in_dir(&master_dir(app)))?;
    let settings_path = data_dir.join("settings.json");
    let settings = Settings::load(&settings_path);
    let resource_dir = app.path().resource_dir().unwrap_or_default();
    let (models_dir, ort_lib) = import::ocr_paths(resource_dir);
    // 起動のたびに、OCR の場所を記録する(配布版で同梱の場所が正しく見つかっているかを、ログで確かめられるように)
    log::record(&data_dir, &format!("OCR: モデル {}({}) / ONNX Runtime {}({})", models_dir.display(), found(&models_dir), ort_lib.display(), found(&ort_lib)));
    let import = import::Import::new(&settings, models_dir, ort_lib);
    let state = AppState {
        con: Mutex::new(con),
        data_dir: data_dir.clone(),
        master_dir: master_dir(app),
        settings: Mutex::new(settings),
        settings_path,
        import,
    };
    app.manage(state);
    import::on_startup(app.handle());
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::CustomProtocol(start_url("/").parse()?))
        .title("Titanokorys")
        .inner_size(1100.0, 800.0)
        .build()?;
    visit_from_env(window);
    Ok(())
}

/// 場所が今あるかの文(ログ用)。
fn found(path: &std::path::Path) -> &'static str {
    if path.exists() { "あり" } else { "無い" }
}

/// 画面の最初の URL(Windows は http://app.localhost、ほかは app://localhost)。
fn start_url(path: &str) -> String {
    let origin = if cfg!(windows) { "http://app.localhost" } else { "app://localhost" };
    format!("{origin}{path}")
}

/// 起動に失敗したとき: 言語に合わせた文をログに書き、ダイアログで知らせる(Windows のリリース版は窓が無いため)。
/// アプリのデータの場所が分からなければ、ログは書けずダイアログだけになる。
fn report_failure(app: &tauri::App, e: &anyhow::Error) {
    let data_dir = app.path().app_data_dir().ok();
    let lang = data_dir
        .as_deref()
        .map(|d| Settings::load(&d.join("settings.json")).lang)
        .unwrap_or(None)
        .unwrap_or_else(i18n::default_lang);
    let tr = Tr(lang);
    let cause = Notice::of(e).text(tr);
    let message = match &data_dir {
        Some(dir) => {
            let log = log::path(dir).display().to_string();
            let message = tr.t("startup-failed", &[("error", i18n::s(cause)), ("log", i18n::s(log))]);
            // ログには画面の文と、開発者向けの詳しい原因を書く
            log::append(dir, &format!("{message} / 詳細: {e:#}"));
            message
        }
        None => {
            let message = tr.t("startup-failed-nolog", &[("error", i18n::s(cause))]);
            eprintln!("{message} / 詳細: {e:#}");
            message
        }
    };
    app.dialog().message(message).title("Titanokorys").kind(MessageDialogKind::Error).blocking_show();
}

/// 画面の JS の失敗・CSP の違反を、ログに書く(WebKit の控え帳は見られないため)。
#[tauri::command]
fn log_js_error(app: AppHandle, message: String, source: String, line: u32) {
    let state = app.state::<AppState>();
    log::append(&state.data_dir, &format!("画面の JS: {message} ({source}:{line})"));
}

/// 画面から開いてよい URL(ペースノートの取得元の案内。これ以外は開かない)。import.html の data-url と同じ文。
const OPEN_URL_ALLOWED: &str = "https://koenvh.nl/wrc/";

/// 画面の案内のリンクを、既定のブラウザで開く。JS には開く権限を渡さず、この殻が上の 1 つの URL だけ開く。
fn open_url_allowed(url: &str) -> bool {
    url == OPEN_URL_ALLOWED
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !open_url_allowed(&url) {
        return Err(format!("この URL は開けません: {url}"));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// 開発中だけ: TITANOKORYS_VISIT=/stages,/insights のように書くと、起動のあと順に画面を開く(2 秒ずつ)。
/// 全画面が CSP の中で動くかを、窓を操作せずに確かめるため。リリース版では何もしない。
fn visit_from_env(window: tauri::WebviewWindow) {
    if !cfg!(debug_assertions) {
        return;
    }
    let Some(list) = std::env::var_os("TITANOKORYS_VISIT") else {
        return;
    };
    let paths: Vec<String> = list.to_string_lossy().split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        for path in paths {
            if let Ok(url) = start_url(&path).parse() {
                let _ = window.navigate(url);
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| match start(app) {
            Ok(()) => Ok(()),
            Err(e) => {
                report_failure(app, &e);
                Err(e.into())
            }
        })
        .invoke_handler(tauri::generate_handler![
            import::import_status,
            import::choose_folder,
            import::set_auto_detect,
            import::count_now,
            import::start_import,
            import::cancel_import,
            import::create_wrc_folder,
            import::import_pacenotes_web,
            import::import_pacenotes_folder,
            import::cancel_pacenotes,
            log_js_error,
            open_url,
        ])
        .register_uri_scheme_protocol("app", |ctx, req| handle(ctx.app_handle(), req))
        .run(tauri::generate_context!())
        .expect("Titanokorys の起動に失敗しました");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_pages_carry_the_policy_and_other_responses_do_not() {
        let html = to_http(router::Response::html("<p>x</p>".to_string()));
        assert_eq!(html.headers().get("Content-Security-Policy").map(|v| v.to_str().unwrap()), Some(CSP));
        let json = to_http(router::Response::text(404, "missing".to_string()));
        assert!(json.headers().get("Content-Security-Policy").is_none());
    }

    #[test]
    fn only_the_pacenote_source_may_be_opened() {
        assert_eq!(OPEN_URL_ALLOWED, "https://koenvh.nl/wrc/");
        assert!(open_url_allowed("https://koenvh.nl/wrc/"));
        assert!(!open_url_allowed("https://koenvh.nl/wrc/x"));
        assert!(!open_url_allowed("file:///etc/passwd"));
    }

    #[test]
    fn the_policy_allows_only_the_app_and_ipc_sources() {
        assert!(CSP.contains("connect-src ipc: http://ipc.localhost"));
        assert!(!CSP.contains("'unsafe-eval'"));
        assert!(!CSP.contains("https:"), "外の通信を許さない");
    }
}
