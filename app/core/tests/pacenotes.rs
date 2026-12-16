//! ペースノートの取り込み(core の pacenotes)。本物の koenvh.nl には接続しない(取得は偽の Fetcher で差し替える)。
//! 読み取りの材料は tests/fixtures/roadbook/ の作り物のページ(公開してよい架空の内容)。
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use anyhow::{anyhow, Result};
use rusqlite::Connection;
use tempfile::TempDir;
use titanokorys_core::db;
use titanokorys_core::ingest::Cancelled;
use titanokorys_core::master::{self, MasterFiles};
use titanokorys_core::pacenotes::{self, Fetcher, PacenoteJob, INTERVAL};

const TALAO: &str = "IndonesiaRally01/00 Talao.html";
const TALANG: &str = "IndonesiaRally01/01 Talanghilirair.html";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn fixture_page(roadbook: &str) -> String {
    fs::read_to_string(fixtures().join("roadbook").join(roadbook)).expect("作り物のページ")
}

/// 偽の取得。URL ごとのページを返し、呼ばれた URL を覚える。fail に入れた URL は失敗させる。
struct FakeFetcher {
    pages: HashMap<String, String>,
    urls: Vec<String>,
    fail: Vec<String>,
}

impl FakeFetcher {
    fn serving(roadbooks: &[&str]) -> Self {
        let pages = roadbooks
            .iter()
            .map(|rb| (pacenotes::page_url(rb).unwrap(), fixture_page(rb)))
            .collect();
        FakeFetcher { pages, urls: vec![], fail: vec![] }
    }
}

impl Fetcher for FakeFetcher {
    fn get(&mut self, url: &str) -> Result<String> {
        self.urls.push(url.to_string());
        if self.fail.iter().any(|f| f == url) {
            return Err(anyhow!("偽の失敗: {url}"));
        }
        self.pages.get(url).cloned().ok_or_else(|| anyhow!("404 {url}"))
    }
}

struct Env {
    _dir: TempDir,
    data: PathBuf,
    master: PathBuf,
    con: Connection,
}

/// stages.csv に 2 コース(roadbook 列の付いたもの)と、roadbook の無い 1 コースを置いて、DB を用意する。
fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let master = dir.path().join("master");
    fs::create_dir_all(&master).unwrap();
    fs::write(
        master.join("stages.csv"),
        format!("stage,roadbook\nTalao,{TALAO}\nTalanghilirair,{TALANG}\nNothing,\n"),
    )
    .unwrap();
    let con = db::connect(&data.join("wrc.db")).unwrap();
    master::sync(&con, &MasterFiles::in_dir(&master)).unwrap();
    Env { _dir: dir, data, master, con }
}

fn pacenote_count(con: &Connection, stage: &str) -> i64 {
    con.query_row(
        "SELECT COUNT(*) FROM pacenotes p JOIN stages s ON s.id = p.stage_id WHERE s.key = ?1",
        [stage],
        |r| r.get(0),
    )
    .unwrap()
}

fn meta(con: &Connection, key: &str) -> Option<String> {
    con.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).ok()
}

fn job<'a>(e: &'a Env, cancel: &'a AtomicBool) -> PacenoteJob<'a> {
    PacenoteJob { con: &e.con, data_dir: &e.data, master_dir: &e.master, cancel }
}

#[test]
fn the_fixture_page_gives_its_name_and_notes_with_entities_undone_and_spaces_collapsed() {
    let book = pacenotes::parse_roadbook(&fixture_page(TALAO)).unwrap();
    assert_eq!(book.name, "Talao");
    assert_eq!(
        book.notes,
        vec![
            (0.10, "⊕ L3 > over crest".to_string()),
            (0.55, "R5 tightens & opens".to_string()),
            (1.02, "HL 4 > into finish".to_string()),
        ]
    );
}

#[test]
fn a_page_without_a_heading_or_table_is_an_error() {
    assert!(pacenotes::parse_roadbook("<p>no heading</p>").is_err());
    assert!(pacenotes::parse_roadbook("<th colspan=2>X <span class=\"distance\">(1.00&nbsp;km)</span>").is_err());
}

#[test]
fn folder_import_from_the_parent_folder_stores_each_stage_and_reports_progress() {
    let e = env();
    let cancel = AtomicBool::new(false);
    // EASportsWRC/Course と同じく、roadbook/ を含む親フォルダを選ぶ
    let mut seen = vec![];
    let n = job(&e, &cancel).folder(&fixtures(), &mut |d, t| seen.push((d, t))).unwrap();
    assert_eq!(n, 2);
    assert_eq!(seen, vec![(0, 2), (1, 2), (2, 2)]);
    assert_eq!(pacenote_count(&e.con, "talao"), 3);
    assert_eq!(pacenote_count(&e.con, "talanghilirair"), 3);
    let seqs: Vec<i64> = e
        .con
        .prepare("SELECT p.seq FROM pacenotes p JOIN stages s ON s.id = p.stage_id WHERE s.key = 'talao' ORDER BY seq")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(seqs, vec![1, 2, 3]);
    assert_eq!(meta(&e.con, "pacenotes_source").as_deref(), Some("folder"));
    assert!(meta(&e.con, "pacenotes_at").is_some());
    assert!(meta(&e.con, "pacenotes").is_some(), "分析の目印も変わる");
}

#[test]
fn folder_import_also_accepts_the_roadbook_folder_itself() {
    let e = env();
    let cancel = AtomicBool::new(false);
    let n = job(&e, &cancel).folder(&fixtures().join("roadbook"), &mut |_, _| {}).unwrap();
    assert_eq!(n, 2);
}

#[test]
fn folder_import_stops_at_a_missing_page_and_keeps_what_was_stored() {
    let e = env();
    let cancel = AtomicBool::new(false);
    let partial = e.data.join("partial");
    let rb = partial.join("roadbook/IndonesiaRally01");
    fs::create_dir_all(&rb).unwrap();
    fs::copy(fixtures().join("roadbook").join(TALAO), rb.join("00 Talao.html")).unwrap();
    let err = job(&e, &cancel).folder(&partial, &mut |_, _| {}).unwrap_err();
    assert!(format!("{err:#}").contains("ロードブックが見つかりません"), "{err:#}");
    assert_eq!(pacenote_count(&e.con, "talao"), 3, "止まるまでの分は残す");
    assert_eq!(pacenote_count(&e.con, "talanghilirair"), 0);
}

#[test]
fn web_import_fetches_the_encoded_urls_caches_the_pages_and_waits_between_requests() {
    let e = env();
    let cancel = AtomicBool::new(false);
    let mut fetcher = FakeFetcher::serving(&[TALAO, TALANG]);
    let mut pauses = vec![];
    let n = job(&e, &cancel)
        .web(&mut fetcher, &mut |d| pauses.push(d), false, &mut |_, _| {})
        .unwrap();
    assert_eq!(n, 2);
    assert_eq!(
        fetcher.urls,
        vec![
            "https://koenvh.nl/wrc/roadbook/IndonesiaRally01/00%20Talao.html".to_string(),
            "https://koenvh.nl/wrc/roadbook/IndonesiaRally01/01%20Talanghilirair.html".to_string(),
        ]
    );
    // 取りに行くのは 2 回。待つのは 2 回目の前の 1 回だけ
    assert_eq!(pauses, vec![INTERVAL]);
    assert_eq!(INTERVAL, Duration::from_millis(500));
    assert!(e.data.join("pacenotes_cache/IndonesiaRally01/00 Talao.html").is_file());
    assert!(e.data.join("pacenotes_cache/IndonesiaRally01/01 Talanghilirair.html").is_file());
    assert_eq!(pacenote_count(&e.con, "talao"), 3);
    assert_eq!(meta(&e.con, "pacenotes_source").as_deref(), Some("koenvh"));
}

#[test]
fn a_failed_run_keeps_what_was_stored_and_resume_skips_the_cached_pages() {
    let e = env();
    let cancel = AtomicBool::new(false);
    // 1 回目: 2 ページ目で失敗する
    let mut broken = FakeFetcher::serving(&[TALAO, TALANG]);
    broken.fail.push(pacenotes::page_url(TALANG).unwrap());
    let err = job(&e, &cancel).web(&mut broken, &mut |_| {}, false, &mut |_, _| {}).unwrap_err();
    assert!(format!("{err:#}").contains("取得できませんでした"), "{err:#}");
    assert_eq!(pacenote_count(&e.con, "talao"), 3, "1 ページ目は DB に入っている");
    assert_eq!(pacenote_count(&e.con, "talanghilirair"), 0);

    // 2 回目: 続きから。取った 1 ページ目は取りに行かない
    let mut ok = FakeFetcher::serving(&[TALAO, TALANG]);
    let n = job(&e, &cancel).web(&mut ok, &mut |_| {}, true, &mut |_, _| {}).unwrap();
    assert_eq!(n, 2);
    assert_eq!(ok.urls, vec![pacenotes::page_url(TALANG).unwrap()]);
    assert_eq!(pacenote_count(&e.con, "talanghilirair"), 3);

    // resume を偽にすると、キャッシュがあってもすべて取り直す
    let mut again = FakeFetcher::serving(&[TALAO, TALANG]);
    job(&e, &cancel).web(&mut again, &mut |_| {}, false, &mut |_, _| {}).unwrap();
    assert_eq!(again.urls.len(), 2);
}

#[test]
fn a_cancel_before_the_run_stops_without_fetching_or_storing() {
    let e = env();
    let cancel = AtomicBool::new(true);
    let mut fetcher = FakeFetcher::serving(&[TALAO, TALANG]);
    let err = job(&e, &cancel).web(&mut fetcher, &mut |_| {}, false, &mut |_, _| {}).unwrap_err();
    assert!(err.downcast_ref::<Cancelled>().is_some(), "{err:#}");
    assert!(fetcher.urls.is_empty());
    assert_eq!(pacenote_count(&e.con, "talao"), 0);
}

#[test]
fn an_unsafe_roadbook_path_in_the_master_is_refused_before_anything_is_fetched() {
    let e = env();
    fs::write(e.master.join("stages.csv"), "stage,roadbook\nTalao,../outside.html\n").unwrap();
    let cancel = AtomicBool::new(false);
    let mut fetcher = FakeFetcher::serving(&[TALAO]);
    let err = job(&e, &cancel).web(&mut fetcher, &mut |_| {}, false, &mut |_, _| {}).unwrap_err();
    assert!(format!("{err:#}").contains("パスが正しくありません"), "{err:#}");
    assert!(fetcher.urls.is_empty());
}
