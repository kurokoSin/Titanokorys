//! 画面の答え合わせ(公開のテスト用 DB で)。同じ DB のコピーを Python 版と Rust 版に読ませ、同じ URL の HTML を比べる。
//!
//! - Python 版が使えるとき(.venv・python/webapp.py・private/tools/render_pages.py が揃う): 両方で描いて比べる。
//!   UPDATE_SNAPSHOTS=1 のときは、一致した Rust 版の出力を tests/fixtures/pages/<番号>.html に書く。
//! - Python 版が無いとき(CI など): Rust 版の出力を、保存したスナップショットと比べる。
//!
//! URL の一覧(URLS)は、画面を Rust に移したタスクが足していく。

#[path = "common/pages.rs"]
mod pages;

use std::fs;

use pages::{build_db, check_same, normalize, python_bin, render_python, render_rust, snapshot_path, Rendered};
use rusqlite::Connection;

/// 比べる URL(番号は並びの順。スナップショットの名前になる)。
const URLS: &[&str] = &[
    // 走行一覧(/)
    "/",
    "/?q=gravel",
    "/?rally=Forum8%20Rally%20Japan",
    "/?car_class=WRC",
    "/?limit=200",
    "/?q=%E5%AD%98%E5%9C%A8%E3%81%97%E3%81%AA%E3%81%84%E8%AA%9E",
    "/?stage=Lake%20Mikawa",
    "/?q=Estonia%20WRX",
    "/?rally=Rally%20Estonia&car=SUBARU+WRX+STI+NR4&limit=5",
    "/?q=%20%20&limit=abc",
    "/?limit=5",
    "/?rally=Rally%20Estonia&limit=5",
    "/?car=Toyota%20GR%20Yaris%20Rally1%20HYBRID%20%2724&stage=Vellavere",
    // ステージ別の一覧(/stages)
    "/stages",
    "/stages?q=ja",
    "/stages?q=%C3%B8",
    // 車種の一覧(/cars)
    "/cars",
    "/cars?q=toyota",
    "/cars?q=%C5%A0KODA%20Rally2",
    // ステージの画面(/stage/<名前>?car=…)。ペースノートの有る・無し、区間が 8 つ、リタイア、車の選択、URL の文字
    "/stage/Vellavere",
    "/stage/Vellavere?car=SUBARU%20WRX%20STI%20NR4",
    "/stage/Lake%20Mikawa",
    "/stage/Lake%20Mikawa?car=Toyota%20GR%20Yaris%20Rally1%20HYBRID%20%2724",
    "/stage/Orewa",
    "/stage/Rousk%C3%A9",
    "/stage/Bergs%C3%B8ytj%C3%B8nn",
    "/stage/Mikolajki",
    // 1 走の詳細(/run/<id>)。区間が 8 つ・ペナルティ・ペースノートの帯、メモ付き、リタイア、保存した直後、前後の走行、区間が無い走行
    "/run/22",
    "/run/22?saved=1",
    "/run/30",
    "/run/3",
    "/run/9",
    "/run/1",
    "/run/29",
    // 練習の分析(/insights)。公開のテスト用 DB では組が少なく、「数が足りない」の表示が多い
    "/insights",
];

#[test]
fn rust_pages_match_python_or_snapshots() {
    let t = tempfile::tempdir().unwrap();
    let rust_db = build_db(&t.path().join("rust"));
    let data_dir = t.path().join("rust_app");
    fs::create_dir_all(&data_dir).unwrap();
    let rust = render_rust(&rust_db, &data_dir, URLS);
    let mut failures = Vec::new();

    match python_bin() {
        Some(py) => {
            let py_db = build_db(&t.path().join("python"));
            let shots = t.path().join("shots");
            let python = render_python(&py, &py_db, &shots, URLS, &t.path().join("work"));
            let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
            for (n, ((url, want), got)) in URLS.iter().zip(&python).zip(&rust).enumerate() {
                match check_same(url, want, got) {
                    Ok(()) if update => write_snapshot(n, got),
                    Ok(()) => {}
                    Err(msg) => failures.push(msg),
                }
            }
        }
        None => {
            eprintln!("skip: Python 版が無いので、スナップショットと比べます");
            for (n, (url, got)) in URLS.iter().zip(&rust).enumerate() {
                match fs::read_to_string(snapshot_path(n)) {
                    Ok(snap) => {
                        let want = Rendered { status: 200, body: snap };
                        if let Err(msg) = check_same(url, &want, got) {
                            failures.push(msg);
                        }
                    }
                    Err(_) => failures.push(format!("{url}: スナップショット {n}.html が無い")),
                }
            }
        }
    }
    assert!(failures.is_empty(), "画面が違う:\n{}", failures.join("\n\n"));
}

/// 一致した Rust 版の出力を保存する(UPDATE_SNAPSHOTS=1)。
fn write_snapshot(n: usize, got: &Rendered) {
    let path = snapshot_path(n);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, &got.body).unwrap();
}

/// 公開のテスト用 DB を Python 版で描けるか(Python が無ければ飛ばす)。
#[test]
fn python_renders_the_stages_page_from_the_fixture_db() {
    let Some(py) = python_bin() else {
        eprintln!("skip: Python 版が無い");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let db = build_db(&t.path().join("python"));
    let out = render_python(&py, &db, &t.path().join("shots"), &["/stages"], &t.path().join("work"));
    assert_eq!(out[0].status, 200);
    assert!(out[0].body.contains("ステージ別"), "Python 版の /stages が描けていない");
}

/// 取り込んだ DB の中身が、テストの前提どおりか(pages_db.sql を作り直したときに気づく)。
#[test]
fn fixture_db_has_the_planned_runs() {
    let t = tempfile::tempdir().unwrap();
    let path = build_db(t.path());
    let con = Connection::open(&path).unwrap();
    let count = |sql: &str| -> i64 { con.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(count("SELECT COUNT(*) FROM v_runs"), 30);
    assert_eq!(count("SELECT COUNT(*) FROM v_runs WHERE car = 'Toyota GR Yaris Rally1 HYBRID ''24' AND stage = 'Vellavere'"), 12);
    assert_eq!(count("SELECT COUNT(*) FROM v_runs WHERE retired = 1"), 1);
    assert_eq!(count("SELECT COUNT(*) FROM runs WHERE memo != ''"), 1);
    assert_eq!(count("SELECT COUNT(*) FROM pacenotes"), 60);
    assert_eq!(count("SELECT COUNT(*) FROM v_runs WHERE \"check\" != 'OK' AND retired = 0"), 0);
}

#[test]
fn normalize_collapses_whitespace_and_gaps_between_tags() {
    assert_eq!(normalize("<p>a   b\n\t c</p>\n  <p>d</p>"), "<p>a b c</p><p>d</p>");
    assert_eq!(normalize("<ul> <li>x</li> </ul>"), "<ul><li>x</li></ul>");
    // 文字の中の空白は 1 つにするだけで、消さない
    assert_eq!(normalize("走行 1 走"), "走行 1 走");
}

#[test]
fn check_same_reports_status_and_body_differences() {
    let ok = Rendered { status: 200, body: "<p>x</p>\n".to_string() };
    assert!(check_same("/a", &ok, &Rendered { status: 200, body: "<p>x</p>\n\n".to_string() }).is_ok());
    let status = check_same("/a", &ok, &Rendered { status: 500, body: String::new() }).unwrap_err();
    assert!(status.contains("状態コード"), "{status}");
    let body = check_same("/a", &ok, &Rendered { status: 200, body: "<p>y</p>".to_string() }).unwrap_err();
    assert!(body.contains("HTML が違う") && body.contains("Rust 版"), "{body}");
}

#[test]
fn strip_tauri_only_removes_marked_elements_with_their_children() {
    use pages::strip_tauri_only;
    // 印の付いた <a> と、中の印の付いた <span> を、要素ごと消す(前後の空白はそのまま残る)
    let nav = r#"<nav>
    <a href="/import" data-tauri-only class="on">取り込み <span class="badge" data-tauri-only hidden></span></a>
    <a href="/">走行一覧</a></nav>"#;
    assert_eq!(normalize(&strip_tauri_only(nav)), "<nav><a href=\"/\">走行一覧</a></nav>");
    // 同じ名前の入れ子は、対応する閉じタグまで消す
    assert_eq!(strip_tauri_only("<div data-tauri-only><div>a</div></div><p>b</p>"), "<p>b</p>");
    // 空要素(input)は開始タグだけ消す
    assert_eq!(strip_tauri_only(r#"<input data-tauri-only><p>x</p>"#), "<p>x</p>");
    // 閉じが無ければ最後まで消す
    assert_eq!(strip_tauri_only("<p>a</p><span data-tauri-only>b"), "<p>a</p>");
    // 印の無い要素や、data-tauri-only を含むだけの名前は消さない
    assert_eq!(strip_tauri_only(r#"<p data-tauri-only-x="1">c</p>"#), r#"<p data-tauri-only-x="1">c</p>"#);
    // 印の付いた <script> も消す(ブラウザ用の JS は Python 版に無い)
    assert_eq!(strip_tauri_only("<script data-tauri-only>if (a < b) {}</script><p>d</p>"), "<p>d</p>");
}
