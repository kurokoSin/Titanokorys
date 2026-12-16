//! 英語の画面(Rust 版だけ)の答え合わせ。公開のテスト用 DB を使い、Python 版は使わない(英語の画面は Python にない)。
//!
//! tests/fixtures/pages_en/<番号>.html と比べる。UPDATE_SNAPSHOTS=1 のときは、今の出力を書き直す。
//!
//! 英語の画面に日本語(ひらがな・カタカナ・漢字)が残っていないかを調べる。除くのは構造で決まるものだけ:
//! script・style・HTML のコメント(コードで、画面の文ではない)と、data-* 属性のうち data-tip 以外
//! (絞り込みの値や検索の索引。見える文ではない。ツールチップの data-tip は見える文なので調べる)。
//! グラフ(svg)・ひとこと総評(verdict)・グラフの文は、すべて英語で出す(Task 3 で翻訳済み)。
//!
//! 英語の画面のテストでは、メモ(作り物)を英語の文に置き換え、探す語を英語にする(公開の fixture は変えない)。

#[path = "common/pages.rs"]
mod pages;

use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use rusqlite::Connection;
use titanokorys_core::db;
use titanokorys_core::router::{self, Ctx, Request};
use titanokorys_core::settings::Lang;

/// 英語の画面で描く URL(番号は並びの順。スナップショットの名前になる)。
/// pages_parity.rs の URL と同じだが、探す語だけ英語にする(入力欄の値に日本語を出さないため)。
const URLS: &[&str] = &[
    "/",
    "/?q=gravel",
    "/?rally=Forum8%20Rally%20Japan",
    "/?car_class=WRC",
    "/?limit=200",
    "/?q=no-such-word",
    "/?stage=Lake%20Mikawa",
    "/?q=Estonia%20WRX",
    "/?rally=Rally%20Estonia&car=SUBARU+WRX+STI+NR4&limit=5",
    "/?q=%20%20&limit=abc",
    "/?limit=5",
    "/?rally=Rally%20Estonia&limit=5",
    "/?car=Toyota%20GR%20Yaris%20Rally1%20HYBRID%20%2724&stage=Vellavere",
    "/stages",
    "/stages?q=ja",
    "/stages?q=%C3%B8",
    "/cars",
    "/cars?q=toyota",
    "/cars?q=%C5%A0KODA%20Rally2",
    "/stage/Vellavere",
    "/stage/Vellavere?car=SUBARU%20WRX%20STI%20NR4",
    "/stage/Lake%20Mikawa",
    "/stage/Lake%20Mikawa?car=Toyota%20GR%20Yaris%20Rally1%20HYBRID%20%2724",
    "/stage/Orewa",
    "/stage/Rousk%C3%A9",
    "/stage/Bergs%C3%B8ytj%C3%B8nn",
    "/stage/Mikolajki",
    "/run/22",
    "/run/22?saved=1",
    "/run/30",
    "/run/3",
    "/run/9",
    "/run/1",
    "/run/29",
    "/insights",
    "/import",
];

/// 日本語の並び(ひらがな・カタカナ・漢字。区切りの「・」は両方の言語で使うので除く)。
fn japanese_runs() -> Regex {
    Regex::new("[\u{3040}-\u{30FA}\u{30FC}-\u{30FF}\u{3400}-\u{9FFF}]+").unwrap()
}

/// 構造で決まる除外を取り除く。script・style・コメントと、data-tip 以外の data-* 属性(見える文ではない)。
fn visible_text_for_check(html: &str) -> String {
    let mut s = remove_blocks(html, "<script", "</script>");
    s = remove_blocks(&s, "<style", "</style>");
    s = remove_blocks(&s, "<!--", "-->");
    let attr = Regex::new(r#"\sdata-([a-z-]+)="[^"]*""#).unwrap();
    attr.replace_all(&s, |c: &regex::Captures| if &c[1] == "tip" { c[0].to_string() } else { String::new() }).into_owned()
}

/// open から close までを取り除く(閉じが無ければ最後まで)。
fn remove_blocks(html: &str, open: &str, close: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find(open) {
        out.push_str(&rest[..i]);
        rest = match rest[i..].find(close) {
            Some(j) => &rest[i + j + close.len()..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// 英語の画面に残っている日本語(見える文・属性の中の、日本語の並び)。
fn unexpected_japanese(html: &str) -> Vec<String> {
    let text = visible_text_for_check(html);
    japanese_runs().find_iter(&text).map(|m| m.as_str().to_string()).collect()
}

/// 英語の画面を描く(メモを英語にした公開の DB のコピーを使う)。
fn render_english(dir: &Path) -> Vec<pages::Rendered> {
    let db_path = pages::build_db(&dir.join("db"));
    {
        let con = Connection::open(&db_path).unwrap();
        con.execute("UPDATE runs SET memo = 'Test memo (made up)' WHERE memo != ''", []).unwrap();
    }
    let con = db::connect(&db_path).unwrap();
    // アプリは起動のときにマスタ(data/)を同期する。国の英語の名前もここで入る(公開の fixture の SQL は v5 のまま)。
    let master = pages::repo_dir().join("data");
    titanokorys_core::master::sync(&con, &titanokorys_core::master::MasterFiles::in_dir(&master)).unwrap();
    let data_dir = dir.join("app");
    fs::create_dir_all(&data_dir).unwrap();
    let ctx = Ctx { con: &con, data_dir: &data_dir, master_dir: &master, lang: Lang::En, import_status: None };
    URLS.iter()
        .map(|url| {
            let res = router::handle(&ctx, &Request::get(url));
            pages::Rendered { status: res.status, body: pages::strip_tauri_only(&String::from_utf8_lossy(&res.body)) }
        })
        .collect()
}

fn snapshot_path(n: usize) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/pages_en/{n}.html"))
}

#[test]
fn english_pages_match_snapshots() {
    let t = tempfile::tempdir().unwrap();
    let rendered = render_english(t.path());
    let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let mut failures = Vec::new();
    for (n, (url, got)) in URLS.iter().zip(&rendered).enumerate() {
        assert_eq!(got.status, 200, "{url}");
        if update {
            fs::create_dir_all(snapshot_path(n).parent().unwrap()).unwrap();
            fs::write(snapshot_path(n), &got.body).unwrap();
            continue;
        }
        match fs::read_to_string(snapshot_path(n)) {
            Ok(want) if want == got.body => {}
            Ok(_) => failures.push(format!("{url}: スナップショット {n}.html と違う(UPDATE_SNAPSHOTS=1 で書き直す)")),
            Err(_) => failures.push(format!("{url}: スナップショット {n}.html が無い")),
        }
    }
    assert!(failures.is_empty(), "英語の画面が違う:\n{}", failures.join("\n"));
}

#[test]
fn english_pages_have_no_japanese() {
    let t = tempfile::tempdir().unwrap();
    let rendered = render_english(t.path());
    let mut failures = Vec::new();
    for (url, got) in URLS.iter().zip(&rendered) {
        let left = unexpected_japanese(&got.body);
        if !left.is_empty() {
            failures.push(format!("{url}: {}", left.join(" / ")));
        }
    }
    assert!(failures.is_empty(), "英語の画面に日本語が残っている(翻訳か、Task 3 の一覧への追加が要る):\n{}", failures.join("\n"));
}

#[test]
fn the_check_finds_japanese_in_visible_text_only() {
    // 見える文・グラフ・ひとこと総評・ツールチップ(data-tip)の日本語は見つける
    assert_eq!(unexpected_japanese("<p>Stages 走行</p>"), vec!["走行".to_string()]);
    assert_eq!(unexpected_japanese(r#"<svg><text>走行</text></svg>"#), vec!["走行".to_string()]);
    assert_eq!(unexpected_japanese(r#"<div class="verdict"><strong>走行</strong></div>"#), vec!["走行".to_string()]);
    assert_eq!(unexpected_japanese(r#"<td data-tip="走行">Ok</td>"#), vec!["走行".to_string()]);
    // 区切りの「・」・script・style・コメント・絞り込みの値などの data-* は除く
    let hidden = concat!(
        "<p>Runs ・ Stages</p>",
        "<script>const x = \"走行\";</script>",
        "<style>/* 走行 */</style>",
        "<!-- 走行 -->",
        r#"<td data-q="走行" data-v="走行">Ok</td>"#,
    );
    assert!(unexpected_japanese(hidden).is_empty(), "{:?}", unexpected_japanese(hidden));
}
