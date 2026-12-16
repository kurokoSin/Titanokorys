//! 取り込みの画面(/import)の状態ごとの HTML。殻が渡す ImportStatus を変えて、主な文言と操作の印を確かめる。
//! 公開のテスト用 DB(pages_db.sql)を一時フォルダに作って、router::handle で描く。

use titanokorys_core::notice::Notice;
use std::path::Path;

use rusqlite::Connection;
use titanokorys_core::db;
use titanokorys_core::import_state::{Counts, ImportStatus, PacenoteRunning, Phase, RunningInfo};
use titanokorys_core::ingest::{Report, RunSummary};
use titanokorys_core::router::{handle, Ctx, Request, Response};
use titanokorys_core::screens::Kind;
use titanokorys_core::settings::Lang;

/// 公開のテスト用 DB を一時フォルダに作り、接続する。
fn open_fixture(dir: &Path) -> Connection {
    let path = dir.join("wrc.db");
    let con = Connection::open(&path).unwrap();
    con.execute_batch(include_str!("fixtures/pages_db.sql")).unwrap();
    drop(con);
    db::connect(&path).unwrap()
}

/// 空の DB(コース一覧も走行も無い)を作り、接続する。
fn open_empty(dir: &Path) -> Connection {
    db::connect(&dir.join("wrc.db")).unwrap()
}

/// 殻が渡す状態(None なら渡さない)で /import を描く。
fn import_html(con: &Connection, dir: &Path, status: Option<&ImportStatus>) -> String {
    let ctx = Ctx { con, data_dir: dir, master_dir: dir, lang: Lang::Ja, import_status: status };
    let res = handle(&ctx, &Request::get("/import"));
    assert_eq!(res.status, 200, "{}", text(&res));
    text(&res)
}

fn text(res: &Response) -> String {
    String::from_utf8_lossy(&res.body).into_owned()
}

/// 1 か所の状態だけを変えた殻の状態。フォルダは存在し、WRC のフォルダがある前提。
fn folder_status() -> ImportStatus {
    ImportStatus {
        folder: Some("/media/usb/PS5".to_string()),
        folder_exists: true,
        has_wrc_folder: true,
        auto_detect: true,
        ..ImportStatus::default()
    }
}

fn counted(new_wrc: usize, known: usize, other: usize) -> Option<Counts> {
    Some(Counts { new_wrc, known, other })
}

#[test]
fn without_a_status_the_folder_is_not_chosen_yet() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let html = import_html(&con, t.path(), None);
    assert!(html.contains("<h1>取り込み</h1>"), "{html}");
    assert!(html.contains("取り込み元のフォルダを選んでください。"), "{html}");
    assert!(html.contains(r#"data-cmd="choose_folder""#), "{html}");
    assert!(!html.contains(r#"id="btn-import""#), "フォルダが無いのに取り込みボタンは出さない");
    assert!(html.contains(r#"id="progress" hidden>"#), "進み具合は隠す: {html}");
}

#[test]
fn a_missing_folder_says_so_and_offers_another_folder() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let status = ImportStatus { folder: Some("/media/usb/PS5".to_string()), folder_exists: false, ..ImportStatus::default() };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(
        html.contains("前回のフォルダ(/media/usb/PS5)が見つかりません。つなぐと自動で探し直します ・ "),
        "{html}"
    );
    assert!(html.contains("別のフォルダを選ぶ"), "{html}");
    assert!(!html.contains(r#"id="btn-import""#), "{html}");
}

#[test]
fn a_folder_name_is_escaped_in_the_page() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let status = ImportStatus { folder: Some("/x/<script>".to_string()), folder_exists: true, ..ImportStatus::default() };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains("/x/&lt;script&gt;"), "{html}");
    assert!(!html.contains("/x/<script>"), "{html}");
}

#[test]
fn counted_images_show_the_main_button_and_the_counts() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    let status = ImportStatus { counts: counted(3, 836, 340), ..folder_status() };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains("取り込む(新しい WRC の画像 3 枚)"), "{html}");
    assert!(html.contains("取り込み済み 836 枚・ほかの画像 340 枚は対象外"), "{html}");
    assert!(!html.contains(r#"data-busy="1""#), "{html}");
    assert!(!html.contains("WRC 用のフォルダを作る"), "WRC のフォルダがあれば作る案内は出さない");
    assert!(html.contains("自動で新しい画像を探す"), "{html}");
    assert!(html.contains(r#"id="auto-detect" data-cmd="set_auto_detect" checked>"#), "自動で探すのトグルはオン: {html}");
}

#[test]
fn zero_new_images_disable_the_main_button() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    let status = ImportStatus { counts: counted(0, 5, 0), ..folder_status() };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains("取り込む(新しい WRC の画像 0 枚)"), "{html}");
    assert!(html.contains(r#"data-busy="0" disabled>"#), "{html}");
}

#[test]
fn a_folder_without_the_wrc_folder_offers_to_make_one() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let status = ImportStatus { has_wrc_folder: false, counts: counted(1, 0, 2), ..folder_status() };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains("WRC 用のフォルダを作る"), "{html}");
    assert!(html.contains("見出しで選びます"), "{html}");
    assert!(html.contains(r#"data-cmd="create_wrc_folder""#), "{html}");
}

#[test]
fn with_auto_detect_off_the_button_asks_to_search_and_the_toggle_is_unchecked() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let status = ImportStatus { auto_detect: false, counts: None, ..folder_status() };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains(r#"<button id="btn-count" data-cmd="count_now">新しい画像を探す</button>"#), "{html}");
    assert!(!html.contains(r#"id="btn-import""#), "まだ数えていないので取り込みボタンは出さない");
    assert!(html.contains(r#"id="auto-detect" data-cmd="set_auto_detect" >"#), "トグルはオフ: {html}");
}

#[test]
fn while_running_the_progress_shows_the_reading_and_the_stop_button() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    let status = ImportStatus {
        counts: counted(12, 0, 0),
        running: Some(RunningInfo {
            phase: Phase::Reading,
            done: 7,
            total: 12,
            file: Some("EA SPORTS™ WRC_20261209230323.png".to_string()),
            kind: Some(Kind::Standings),
            stage: Some("Vellavere".to_string()),
        }),
        ..folder_status()
    };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains("取り込み中…"), "{html}");
    assert!(html.contains(r#"data-busy="1""#), "{html}");
    assert!(html.contains("7 / 12 枚 ・ 読み取り中: 結果画面(Vellavere)"), "{html}");
    assert!(html.contains(r#"<button id="btn-cancel" data-cmd="cancel_import">止める</button>"#), "{html}");
    assert!(html.contains(r#"id="progress" >"#), "進み具合の欄は見える: {html}");
}

#[test]
fn while_scanning_the_progress_counts_the_candidates() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let status = ImportStatus {
        running: Some(RunningInfo { phase: Phase::Scanning, done: 3, total: 40, file: None, kind: None, stage: None }),
        ..folder_status()
    };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains("3 / 40 件を調べています"), "{html}");
}

#[test]
fn after_an_import_the_result_lists_the_runs_with_links_and_the_notes_with_hints() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    // 公開のテスト用 DB の走行を 1 つ、検証の注意(スプリット欠け)のある走行にする
    let (id, key): (i64, String) =
        con.query_row("SELECT id, run_key FROM runs ORDER BY id LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    con.execute("UPDATE runs SET check_status = 'スプリット欠け(4区間のみ)' WHERE id = ?1", [id]).unwrap();
    let report = Report {
        added_runs: vec![RunSummary {
            run_key: key,
            taken_at: "2026-12-09 23:03:23".to_string(),
            stage: "Vellavere".to_string(),
            car: "Toyota GR Yaris Rally1 HYBRID '24".to_string(),
            time: "03:12.345".to_string(),
            retired: false,
            pb_update: true,
        }],
        pb_updates: 1,
        images: 9,
        copied: 2,
        skipped_non_wrc: 1,
        warnings: vec![Notice::new("notice-read", &[("name", "EA SPORTS™ WRC_x.png"), ("error", "broken")])],
        time_warnings: vec![Notice::new("notice-time-file", &[("name", "a.png")])],
        ..Report::default()
    };
    let status = ImportStatus { counts: counted(0, 9, 1), last_report: Some(report), ..folder_status() };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains("新しい走行 1 件 ・ 自己ベスト更新 1 件"), "{html}");
    assert!(html.contains(&format!(r#"href="/run/{id}""#)), "1 走の詳細へのリンク: {html}");
    assert!(html.contains("03:12.345"), "{html}");
    assert!(html.contains("SPLITS の『5-8』のページも撮ると埋まります"), "{html}");
    assert!(html.contains("PS5 のスクショか確かめてください"), "{html}");
    assert!(html.contains("ダウンロードした画像だと時刻がずれます"), "{html}");
    assert!(html.contains("WRC の画面でない画像などが 1 枚あり、対象外にしました"), "{html}");
}

#[test]
fn a_result_with_a_missing_run_has_no_link_and_an_unknown_car_gets_its_hint() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let report = Report {
        added_runs: vec![RunSummary {
            run_key: "no-such-key".to_string(),
            taken_at: "2026-12-09 23:03:23".to_string(),
            stage: "Orewa".to_string(),
            car: "Foo".to_string(),
            time: "01:00.000".to_string(),
            retired: true,
            pb_update: false,
        }],
        warnings: vec![Notice::new("notice-car-spec", &[("name", "x.png"), ("car", "Foo")])],
        ..Report::default()
    };
    let status = ImportStatus { counts: counted(0, 0, 0), last_report: Some(report), ..folder_status() };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(!html.contains("/run/"), "DB に無い走行はリンクを付けない: {html}");
    assert!(html.contains("リタイア"), "{html}");
    assert!(html.contains("車両選択画面も撮ると、車名を照合できます"), "{html}");
}

#[test]
fn pacenotes_without_any_course_explain_and_offer_the_two_sources() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let html = import_html(&con, t.path(), Some(&folder_status()));
    assert!(html.contains("ペースノートは、ステージの区間の帯と、練習の分析の弱点に使います。"), "{html}");
    assert!(html.contains("https://koenvh.nl/wrc/"), "{html}");
    assert!(html.contains("koenvh.nl から取り込む"), "{html}");
    assert!(html.contains("ダウンロード済みのフォルダから読む"), "{html}");
    assert!(!html.contains("続きから取り込む"), "{html}");
    assert!(!html.contains("取り込み直す"), "{html}");
}

#[test]
fn pacenotes_for_every_course_show_the_one_line_summary() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    con.execute_batch("UPDATE stages SET in_master = 0; UPDATE stages SET in_master = 1 WHERE id IN (SELECT stage_id FROM pacenotes);")
        .unwrap();
    let courses: i64 = con.query_row("SELECT COUNT(DISTINCT stage_id) FROM pacenotes", [], |r| r.get(0)).unwrap();
    let html = import_html(&con, t.path(), Some(&folder_status()));
    assert!(html.contains(&format!("ペースノート: {courses} コース取り込み済み ・ ")), "{html}");
    assert!(html.contains("取り込み直す"), "{html}");
    assert!(!html.contains("ダウンロード済みのフォルダから読む"), "取り込み済みなら説明は出さない");
}

#[test]
fn a_partial_pacenote_import_offers_to_resume() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    con.execute_batch(
        "UPDATE stages SET in_master = 0;
         UPDATE stages SET in_master = 1 WHERE id IN (SELECT stage_id FROM pacenotes);
         UPDATE stages SET in_master = 1 WHERE id = (SELECT id FROM stages WHERE id NOT IN (SELECT stage_id FROM pacenotes) LIMIT 1);",
    )
    .unwrap();
    let html = import_html(&con, t.path(), Some(&folder_status()));
    assert!(html.contains("続きから取り込む"), "{html}");
    assert!(html.contains("コースまで取り込み済みです。"), "{html}");
    assert!(html.contains(r#"data-resume="1""#), "{html}");
}

#[test]
fn the_page_guards_for_a_browser_without_tauri_and_keeps_the_tauri_names() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    // 操作の名前は、状態によって出る場所が違う(フォルダ・数えた結果・取り込み中)ので、いくつかの状態をまとめて見る
    let none = import_html(&con, t.path(), None);
    let not_counted = import_html(&con, t.path(), Some(&ImportStatus { counts: None, ..folder_status() }));
    let counted_html = import_html(
        &con,
        t.path(),
        Some(&ImportStatus { counts: counted(1, 0, 0), has_wrc_folder: false, ..folder_status() }),
    );
    let html = format!("{none}{not_counted}{counted_html}");
    assert!(none.contains(r#"id="no-tauri" hidden>"#), "{none}");
    assert!(html.contains("window.__TAURI__"), "{html}");
    for cmd in [
        "choose_folder",
        "set_auto_detect",
        "count_now",
        "start_import",
        "cancel_import",
        "create_wrc_folder",
        "import_pacenotes_web",
        "import_pacenotes_folder",
        "cancel_pacenotes",
    ] {
        assert!(html.contains(cmd), "{cmd} が無い");
    }
    for event in ["import-progress", "import-done", "import-counts", "pacenotes-progress", "pacenotes-done"] {
        assert!(html.contains(&format!(r#"listen("{event}""#)), "{event} が無い");
    }
}

#[test]
fn the_menu_starts_with_the_import_item_only_inside_the_app() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    let ctx = Ctx { con: &con, data_dir: t.path(), master_dir: t.path(), lang: Lang::Ja, import_status: None };
    let home = text(&handle(&ctx, &Request::get("/")));
    let nav = &home[home.find("<nav>").unwrap()..home.find("</nav>").unwrap()];
    let first = nav.find("取り込み").expect("取り込みの項目");
    assert!(first < nav.find("走行一覧").unwrap(), "{nav}");
    assert!(nav.contains(r#"<a href="/import" data-tauri-only>取り込み"#), "{nav}");
    assert!(nav.contains(r#"id="import-badge" data-tauri-only hidden data-title="新しい画像 # 枚">"#), "{nav}");
    let import = text(&handle(&ctx, &Request::get("/import")));
    assert!(import.contains(r#"<a href="/import" data-tauri-only class="on">"#), "取り込みの画面では選ばれた印");
}

#[test]
fn a_new_best_run_gets_the_best_badge_and_an_error_is_shown_above_the_page() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let report = Report {
        added_runs: vec![RunSummary {
            run_key: "no-such-key".to_string(),
            taken_at: "2026-12-09 23:03:23".to_string(),
            stage: "Orewa".to_string(),
            car: "Foo".to_string(),
            time: "01:00.000".to_string(),
            retired: false,
            pb_update: true,
        }],
        pb_updates: 1,
        ..Report::default()
    };
    let status = ImportStatus { last_report: Some(report), ..folder_status() };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains(r#"<span class="badge best">自己ベスト更新</span>"#), "{html}");
    assert!(html.contains(r#"id="import-error" role="alert" hidden>"#), "エラーが無いときは隠す: {html}");

    let cause = Notice::new("notice-ort-missing", &[("path", "/x/libonnxruntime.so")]);
    let failed = ImportStatus { error: Some(Notice::new("notice-ocr-not-ready", &[]).with("error", cause)), ..folder_status() };
    let html = import_html(&con, t.path(), Some(&failed));
    assert!(
        html.contains(r#"id="import-error" role="alert">OCR を準備できませんでした: ONNX Runtime が見つかりません: /x/libonnxruntime.so(環境変数 TITANOKORYS_ORT で場所を指定してください)</p>"#),
        "{html}"
    );
}

#[test]
fn a_running_pacenote_job_shows_its_progress_and_stop_and_disables_the_start_buttons() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    // 画面を開き直しても、動いているペースノートの進み具合と「止める」が出る
    let status = ImportStatus {
        counts: counted(2, 0, 0),
        pacenote_running: Some(PacenoteRunning { done: 3, total: 10 }),
        ..folder_status()
    };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(html.contains(r#"id="pacenote-status">3 / 10 コースを取り込んでいます</p>"#), "{html}");
    assert!(html.contains(r#"id="pacenote-actions">"#), "{html}");
    assert!(html.contains(r#"<button data-cmd="cancel_pacenotes">止める</button>"#), "{html}");
    assert!(html.contains(r#"data-cmd="import_pacenotes_folder" disabled>"#), "{html}");
    assert!(html.contains(r#"data-resume="0" disabled>koenvh.nl から取り込む"#), "{html}");
    assert!(html.contains(r#"data-busy="0" disabled>"#), "ペースノートの最中は取り込みを始められない: {html}");
}

#[test]
fn while_busy_the_count_button_is_disabled_and_the_idle_page_is_unchanged() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let busy = ImportStatus {
        counts: None,
        pacenote_running: Some(PacenoteRunning { done: 0, total: 5 }),
        ..folder_status()
    };
    let html = import_html(&con, t.path(), Some(&busy));
    assert!(html.contains(r#"<button id="btn-count" data-cmd="count_now" disabled>新しい画像を探す</button>"#), "{html}");

    let idle = import_html(&con, t.path(), Some(&ImportStatus { counts: None, ..folder_status() }));
    assert!(idle.contains(r#"<button id="btn-count" data-cmd="count_now">新しい画像を探す</button>"#), "{idle}");
    assert!(idle.contains(r#"id="pacenote-status" hidden>"#), "{idle}");
    assert!(idle.contains(r#"id="pacenote-actions" hidden>"#), "{idle}");
}

#[test]
fn a_pacenote_error_is_shown_in_the_pacenote_section_and_not_in_the_import_error() {
    let t = tempfile::tempdir().unwrap();
    let con = open_empty(t.path());
    let status = ImportStatus {
        pacenote_error: Some(Notice::new("notice-pn-fetch", &[("url", "https://koenvh.nl/x"), ("error", "timeout")])),
        ..folder_status()
    };
    let html = import_html(&con, t.path(), Some(&status));
    assert!(
        html.contains(r#"id="pacenote-error" role="alert">ペースノートのページを取得できませんでした: https://koenvh.nl/x: timeout</p>"#),
        "{html}"
    );
    assert!(html.contains(r#"id="import-error" role="alert" hidden>"#), "スクショの取り込みの欄は空のまま: {html}");
}

/// 英語の取り込みの画面: 注意の文(走行・画像・直し方)が英語で出て、画面(script を除く)に日本語が残らない。
#[test]
fn import_notes_are_in_english() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    let report = Report {
        skipped_non_wrc: 1,
        warnings: vec![
            Notice::new("notice-car-spec", &[("name", "x.png"), ("car", "Foo")]),
            Notice::new("notice-read", &[("name", "b.png"), ("error", "broken")]),
        ],
        time_warnings: vec![Notice::new("notice-time-file", &[("name", "a.png")])],
        ..Report::default()
    };
    let status = ImportStatus { counts: counted(0, 9, 1), last_report: Some(report), ..folder_status() };
    let ctx = Ctx { con: &con, data_dir: t.path(), master_dir: t.path(), lang: Lang::En, import_status: Some(&status) };
    let res = handle(&ctx, &Request::get("/import"));
    assert_eq!(res.status, 200);
    let html = text(&res);
    for want in [
        "Skipped 1 image (not a WRC screen, or could not be read)",
        "x.png: the car name &#39;Foo&#39; on the vehicle screen is not in data/cars.csv",
        "Also capture the vehicle select screen so the car name can be matched",
        "Check that these are PS5 screenshots",
        "a.png: the capture time could not be read from the file name",
        "Downloaded images have shifted times",
    ] {
        assert!(html.contains(want), "{want}: {html}");
    }
    // 画面の文だけを見る(script・style の中の JS や CSS の注釈、HTML のコメントは除く)
    let visible = regex::Regex::new(r"(?s)<script.*?</script>|<style.*?</style>|<!--.*?-->").unwrap().replace_all(&html, "");
    let japanese = regex::Regex::new("[\u{3040}-\u{30FA}\u{30FC}-\u{30FF}\u{3400}-\u{9FFF}]+").unwrap();
    let left: Vec<&str> = japanese.find_iter(&visible).map(|m| m.as_str()).collect();
    assert!(left.is_empty(), "英語の取り込みの画面に日本語が残っている: {left:?}");
}

/// 取り込みの失敗の注意(画面の上・ペースノートの欄)は、英語の画面で英語だけになる。
/// 失敗の種類を一通り並べ、どれも日本語が残らず、キーのまま出ないことを確かめる。
#[test]
fn every_failure_message_is_english_on_the_english_page() {
    let t = tempfile::tempdir().unwrap();
    let con = open_fixture(t.path());
    let ort = Notice::new("notice-ort-missing", &[("path", "/x/libonnxruntime.so")]);
    let failures = vec![
        Notice::new("job-busy", &[]),
        Notice::new("job-internal", &[]),
        Notice::new("notice-cancelled", &[]),
        Notice::new("notice-ocr-not-ready", &[]).with("error", ort),
        Notice::new("notice-ort-load", &[("path", "/x/libonnxruntime.so"), ("error", "no such file")]),
        Notice::new("notice-ocr-model-def", &[]),
        Notice::new("notice-ocr-model-missing", &[("names", "det.onnx"), ("dir", "/x/models")]),
        Notice::new("notice-ocr-init", &[("error", "bad session")]),
        Notice::new("notice-ocr-run", &[("error", "bad input")]),
        Notice::new("notice-open-image", &[("path", "/x/a.png"), ("error", "truncated")]),
        Notice::new("notice-no-file-name", &[("path", "/")]),
        Notice::new("notice-settings-save", &[("error", "read-only")]),
        Notice::new("notice-copy", &[("name", "a.png"), ("error", "disk full")]),
        Notice::new("notice-read", &[("name", "b.png"), ("error", "broken")]),
        Notice::new("notice-raw", &[("error", "disk full")]),
        Notice::new("import-need-folder", &[]),
        Notice::new("import-err-folder-missing", &[("folder", "/x/usb")]),
        Notice::new("import-wrc-folder-failed", &[("error", "permission denied")]),
        Notice::new("import-open-failed", &[("error", "no opener")]),
        Notice::new("notice-pn-heading", &[]),
        Notice::new("notice-pn-tbody", &[]),
        Notice::new("notice-pn-tbody-end", &[]),
        Notice::new("notice-pn-km", &[("km", "x.y")]),
        Notice::new("notice-pn-roadbook-path", &[("path", "../x")]),
        Notice::new("notice-pn-cache-page", &[("path", "Pulperia"), ("error", "bad page")]),
        Notice::new("notice-pn-fetch", &[("url", "https://koenvh.nl/x"), ("error", "timeout")]),
        Notice::new("notice-pn-read", &[("path", "Pulperia"), ("error", "bad page")]),
        Notice::new("notice-pn-not-found", &[("path", "/x/roadbook/a.html")]),
        Notice::new("notice-pn-stages-missing", &[("path", "/x/stages.csv")]),
        Notice::new("notice-pn-cache-path", &[("path", "/")]),
    ];
    let car = Notice::new("notice-car-spec", &[("name", "x.png")]).with("car", Notice::new("car-unread", &[]));
    let mut all = failures.clone();
    all.push(car);
    let hidden = regex::Regex::new(r"(?s)<script.*?</script>|<style.*?</style>|<!--.*?-->").unwrap();
    let japanese = regex::Regex::new("[\u{3040}-\u{30FA}\u{30FC}-\u{30FF}\u{3400}-\u{9FFF}]+").unwrap();
    for notice in &all {
        let text_en = notice.text(titanokorys_core::i18n::Tr(Lang::En));
        assert!(!text_en.contains(notice.key), "{} に英語の文が無い: {text_en}", notice.key);
        let status = ImportStatus {
            error: Some(notice.clone()),
            pacenote_error: Some(notice.clone()),
            ..folder_status()
        };
        let ctx = Ctx { con: &con, data_dir: t.path(), master_dir: t.path(), lang: Lang::En, import_status: Some(&status) };
        let res = handle(&ctx, &Request::get("/import"));
        assert_eq!(res.status, 200);
        let html = text(&res);
        let visible = hidden.replace_all(&html, "");
        let left: Vec<&str> = japanese.find_iter(&visible).map(|m| m.as_str()).collect();
        assert!(left.is_empty(), "{} の英語の画面に日本語が残っている: {left:?}", notice.key);
    }
}
