//! 取り込みの流れ(ingest)を、OCR を使わずに確かめる。画像の代わりにダミーのファイルを置き、
//! その中身の sha1 で公開 fixture の JSON を ocr_cache に置く(キャッシュ優先)か、fake の Reader で読ませる。

#[allow(dead_code)] // ingest では fixture_shots を使わない
mod common;

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{bail, Result};
use rusqlite::Connection;
use serde_json::Value;
use titanokorys_core::db;
use titanokorys_core::ingest::{ingest, Cancelled, Paths, Progress, Readers, Report};
use titanokorys_core::ocr::{NotWrcAspect, Reader};
use titanokorys_core::screens::Kind;
use titanokorys_core::shot::{self, CacheData, CacheEntry};

/// 取り込み元の WRC のフォルダ名(ASCII。見つかれば見出しは調べない)。
const WRC_FOLDER: &str = "EA SPORTS WRC";

fn master_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ocr")
}

/// 公開 fixture の名前(20261209230323 など。名前順)。
fn stems() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(fixture_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// fixture の名前から、Python 版の画像の名前。
fn image_name(stem: &str) -> String {
    format!("EA SPORTS™ WRC_{stem}.png")
}

/// 画像の中身は名前ごとに違うものにする(sha1 で fixture を引けるように)。
fn image_bytes(stem: &str) -> Vec<u8> {
    format!("dummy image {stem}").into_bytes()
}

/// dir に fixture の画像を全部置く。置いた場所を返す。
fn write_images(dir: &Path) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    for stem in stems() {
        fs::write(dir.join(image_name(&stem)), image_bytes(&stem)).unwrap();
    }
    dir.to_path_buf()
}

/// アプリのデータの screenshots に画像を置き、その sha1 でキャッシュ(fixture の JSON)も置く。
fn app_data_with_caches(data: &Path) {
    let folder = data.join("screenshots").join(WRC_FOLDER);
    write_images(&folder);
    fs::create_dir_all(data.join("ocr_cache")).unwrap();
    for stem in stems() {
        let sha = shot::sha1_file(&folder.join(image_name(&stem))).unwrap();
        let from = fixture_dir().join(format!("{stem}.json"));
        fs::copy(from, data.join("ocr_cache").join(format!("{sha}.json"))).unwrap();
    }
}

fn paths(data: &Path) -> Paths {
    Paths {
        data_dir: data.to_path_buf(),
        models_dir: data.join("no-models"),
        ort_lib: data.join("no-ort"),
        master_dir: master_dir(),
    }
}

fn expected_runs() -> Vec<Value> {
    common::expected()["runs"].as_array().unwrap().clone()
}

/// OCR を呼んだら失敗する Reader の作り方(キャッシュが全部あるときに使う)。
fn no_ocr<'a>() -> Readers<'a> {
    Readers::new(|| bail!("OCR を呼んではいけない(キャッシュが全部あるはず)"))
}

/// fixture の JSON を読んで返す fake の Reader。呼ばれた回数を数える。
struct FakeReader {
    calls: Rc<Cell<usize>>,
}

impl Reader for FakeReader {
    fn read_image(&mut self, path: &Path) -> Result<CacheData> {
        self.calls.set(self.calls.get() + 1);
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let stem = name.strip_prefix("EA SPORTS™ WRC_").and_then(|s| s.strip_suffix(".png")).unwrap();
        Ok(shot::load_cache(&fixture_dir().join(format!("{stem}.json"))).and_then(CacheEntry::into_data).unwrap())
    }

    fn quick_header(&mut self, _path: &Path) -> Result<Option<Kind>> {
        Ok(Some(Kind::ResultsOther))
    }
}

/// 取り込みの結果の走行(taken_at, stage, time)を、fixture の runs と同じ順で比べる。
fn assert_added_match_fixture(report: &Report) {
    let want = expected_runs();
    assert_eq!(report.added_runs.len(), want.len(), "新しい走行の数");
    for (got, want) in report.added_runs.iter().zip(&want) {
        assert_eq!(got.taken_at, want["taken_at"].as_str().unwrap());
        assert_eq!(got.stage, want["stage"].as_str().unwrap());
        assert_eq!(got.time, want["time"].as_str().unwrap());
    }
}

fn count_screenshot_runs(con: &Connection) -> i64 {
    con.query_row("SELECT COUNT(*) FROM v_runs WHERE origin = 'screenshot' AND stale = 0", [], |r| r.get(0)).unwrap()
}

fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}

/// 進み具合の件数(取り込み元の調べ・画像の読みのどちらも)。
fn counts(p: &Progress) -> (usize, usize) {
    match p {
        Progress::Scanning { done, total } | Progress::Reading { done, total, .. } => (*done, *total),
    }
}

#[test]
fn cache_only_ingest_builds_the_fixture_runs_without_ocr() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    app_data_with_caches(&data);
    let con = db::connect(&data.join("wrc.db")).unwrap();

    let mut readers = no_ocr();
    let report = ingest(&paths(&data), &con, None, &mut readers, |_: Progress| {}, &no_cancel()).unwrap();

    assert_eq!(report.ocr_read, 0, "キャッシュがあるのに OCR を呼んだ");
    assert_eq!(report.images, stems().len());
    assert_added_match_fixture(&report);
    assert_eq!(count_screenshot_runs(&con), expected_runs().len() as i64);
    assert!(report.pb_updates >= 1 && report.pb_updates <= report.added_runs.len(), "自己ベスト更新: {}", report.pb_updates);
    let flagged = report.added_runs.iter().filter(|r| r.pb_update).count();
    assert_eq!(flagged, report.pb_updates, "走行ごとの自己ベスト更新の印と件数が合わない");
    assert!(report.warnings.is_empty(), "注意: {:?}", report.warnings);
}

#[test]
fn second_ingest_adds_nothing_and_reuses_caches() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    app_data_with_caches(&data);
    let con = db::connect(&data.join("wrc.db")).unwrap();
    ingest(&paths(&data), &con, None, &mut no_ocr(), |_: Progress| {}, &no_cancel()).unwrap();

    let report = ingest(&paths(&data), &con, None, &mut no_ocr(), |_: Progress| {}, &no_cancel()).unwrap();
    assert!(report.added_runs.is_empty());
    assert_eq!(report.updated_runs, expected_runs().len());
    assert_eq!(report.removed_runs, 0);
    assert_eq!(count_screenshot_runs(&con), expected_runs().len() as i64);
}

#[test]
fn fake_reader_is_used_only_for_images_without_a_cache() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    write_images(&data.join("screenshots").join(WRC_FOLDER)); // キャッシュは無い
    let con = db::connect(&data.join("wrc.db")).unwrap();
    let calls = Rc::new(Cell::new(0));
    let mut readers = Readers::new({
        let calls = calls.clone();
        move || Ok(Box::new(FakeReader { calls: calls.clone() }) as Box<dyn Reader>)
    });

    let mut seen = Vec::new();
    let report = ingest(&paths(&data), &con, None, &mut readers, |p: Progress| seen.push(p), &no_cancel()).unwrap();

    let n = stems().len();
    assert_eq!(calls.get(), n, "OCR は画像ごとに 1 回");
    assert_eq!(report.ocr_read, n);
    assert_eq!(seen.len(), n);
    assert_eq!(seen.last().map(counts), Some((n, n)));
    assert_added_match_fixture(&report);
    assert_eq!(fs::read_dir(data.join("ocr_cache")).unwrap().count(), n, "読んだ結果がキャッシュに残る");

    // 2 回目はキャッシュを使うので、Reader は呼ばれない
    ingest(&paths(&data), &con, None, &mut readers, |_: Progress| {}, &no_cancel()).unwrap();
    assert_eq!(calls.get(), n);
}

#[test]
fn a_missing_cache_without_a_working_engine_stops_the_ingest() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    write_images(&data.join("screenshots").join(WRC_FOLDER));
    let con = db::connect(&data.join("wrc.db")).unwrap();
    let err = ingest(&paths(&data), &con, None, &mut no_ocr(), |_: Progress| {}, &no_cancel())
        .expect_err("OCR を準備できないので止まる");
    assert!(err.to_string().contains("OCR を呼んではいけない"), "{err}");
    assert_eq!(count_screenshot_runs(&con), 0, "途中で止まったら DB は変えない");
}

#[test]
fn a_missing_onnx_runtime_is_reported_only_when_ocr_is_actually_needed() {
    // キャッシュが全部あるなら ONNX Runtime が無くても取り込める。OCR が要るところで初めて、理由を付けて止まる
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    app_data_with_caches(&data);
    let con = db::connect(&data.join("wrc.db")).unwrap();
    let (models, ort) = (data.join("no-models"), data.join("no-ort"));
    let report = ingest(&paths(&data), &con, None, &mut Readers::ocr(&models, &ort), |_: Progress| {}, &no_cancel()).unwrap();
    assert_eq!(report.ocr_read, 0);

    let fresh = t.path().join("fresh");
    write_images(&fresh.join("screenshots").join(WRC_FOLDER));
    let con = db::connect(&fresh.join("wrc.db")).unwrap();
    let err = ingest(&paths(&fresh), &con, None, &mut Readers::ocr(&models, &ort), |_: Progress| {}, &no_cancel())
        .expect_err("キャッシュが無い画像は OCR が要る");
    let text = format!("{err:#}");
    assert!(text.contains("ONNX Runtime が見つかりません"), "{text}");
    assert!(text.contains("TITANOKORYS_ORT"), "直し方を書く: {text}");
}

#[test]
fn import_copies_new_images_and_counts_known_ones_on_the_second_run() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    let src = t.path().join("usb").join("PS5");
    write_images(&src.join(WRC_FOLDER));
    fs::create_dir_all(data.join("ocr_cache")).unwrap();
    for stem in stems() {
        let sha = shot::sha1_file(&src.join(WRC_FOLDER).join(image_name(&stem))).unwrap();
        fs::copy(fixture_dir().join(format!("{stem}.json")), data.join("ocr_cache").join(format!("{sha}.json"))).unwrap();
    }
    let con = db::connect(&data.join("wrc.db")).unwrap();

    let first = ingest(&paths(&data), &con, Some(&src), &mut no_ocr(), |_: Progress| {}, &no_cancel()).unwrap();
    assert_eq!(first.copied, stems().len());
    assert_eq!(first.known, 0);
    assert_added_match_fixture(&first);
    assert!(data.join("screenshots").join(WRC_FOLDER).join(image_name(&stems()[0])).exists());

    let second = ingest(&paths(&data), &con, Some(&src), &mut no_ocr(), |_: Progress| {}, &no_cancel()).unwrap();
    assert_eq!(second.copied, 0);
    assert_eq!(second.known, stems().len());
    assert!(second.added_runs.is_empty());
}

#[test]
fn cancel_stops_before_any_database_change() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    app_data_with_caches(&data);
    let con = db::connect(&data.join("wrc.db")).unwrap();
    let cancel = AtomicBool::new(true);
    let err = ingest(&paths(&data), &con, None, &mut no_ocr(), |_: Progress| {}, &cancel).expect_err("止まる");
    assert_eq!(err.downcast_ref::<Cancelled>(), Some(&Cancelled));
    assert_eq!(count_screenshot_runs(&con), 0);
}

#[test]
fn images_that_are_not_wrc_sized_are_counted_not_fatal() {
    struct NotWrc;
    impl Reader for NotWrc {
        fn read_image(&mut self, _path: &Path) -> Result<CacheData> {
            Err(NotWrcAspect { width: 2560, height: 1080 }.into())
        }
        fn quick_header(&mut self, _path: &Path) -> Result<Option<Kind>> {
            Ok(None)
        }
    }
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    write_images(&data.join("screenshots").join(WRC_FOLDER));
    let con = db::connect(&data.join("wrc.db")).unwrap();
    let mut readers = Readers::new(|| Ok(Box::new(NotWrc) as Box<dyn Reader>));
    let report = ingest(&paths(&data), &con, None, &mut readers, |_: Progress| {}, &no_cancel()).unwrap();
    assert_eq!(report.unsupported_aspect, stems().len());
    assert_eq!(report.ocr_read, 0);
    assert!(report.added_runs.is_empty());
    assert!(report.warnings.is_empty());
}

/// 取り込み元の見出しを調べている途中で cancel が立つと、コピーも DB の変更も無しで Cancelled になる。
#[test]
fn cancel_during_the_folder_scan_copies_nothing() {
    /// 2 回目の見出しを調べたあとで cancel を立てる。
    struct CancelOnSecond {
        cancel: Arc<AtomicBool>,
        calls: Rc<Cell<usize>>,
    }
    impl Reader for CancelOnSecond {
        fn read_image(&mut self, _path: &Path) -> Result<CacheData> {
            bail!("見出しの確認だけのはず")
        }
        fn quick_header(&mut self, _path: &Path) -> Result<Option<Kind>> {
            self.calls.set(self.calls.get() + 1);
            if self.calls.get() == 2 {
                self.cancel.store(true, Ordering::Relaxed);
            }
            Ok(Some(Kind::ResultsOther))
        }
    }
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    let src = t.path().join("usb").join("PS5");
    for name in ["a.png", "b.png", "c.png", "d.png"] {
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join(name), name.as_bytes()).unwrap(); // WRC のフォルダは無い(見出しを調べる)
    }
    let con = db::connect(&data.join("wrc.db")).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let calls = Rc::new(Cell::new(0));
    let mut readers = Readers::new({
        let (cancel, calls) = (cancel.clone(), calls.clone());
        move || Ok(Box::new(CancelOnSecond { cancel: cancel.clone(), calls: calls.clone() }) as Box<dyn Reader>)
    });

    let mut seen = Vec::new();
    let err = ingest(&paths(&data), &con, Some(&src), &mut readers, |p: Progress| seen.push(p), &cancel)
        .expect_err("止まる");

    assert_eq!(err.downcast_ref::<Cancelled>(), Some(&Cancelled));
    assert_eq!(seen.iter().map(counts).collect::<Vec<_>>(), vec![(1, 4), (2, 4)], "候補ごとの進み具合");
    assert!(!data.join("screenshots").exists(), "コピーしていない");
    assert_eq!(count_screenshot_runs(&con), 0);
    let remembered: i64 = con.query_row("SELECT COUNT(*) FROM skipped_images", [], |r| r.get(0)).unwrap();
    assert_eq!(remembered, 0, "止まったら WRC でない記録も書かない");
}

/// WRC の大きさでなかった画像は、次の取り込みでは OCR を呼ばずに数えるだけにする。
#[test]
fn unsupported_images_are_remembered_and_not_read_again() {
    struct NotWrc {
        calls: Rc<Cell<usize>>,
    }
    impl Reader for NotWrc {
        fn read_image(&mut self, _path: &Path) -> Result<CacheData> {
            self.calls.set(self.calls.get() + 1);
            Err(NotWrcAspect { width: 2560, height: 1080 }.into())
        }
        fn quick_header(&mut self, _path: &Path) -> Result<Option<Kind>> {
            Ok(None)
        }
    }
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    write_images(&data.join("screenshots").join(WRC_FOLDER));
    let con = db::connect(&data.join("wrc.db")).unwrap();
    let calls = Rc::new(Cell::new(0));
    let mut readers = Readers::new({
        let calls = calls.clone();
        move || Ok(Box::new(NotWrc { calls: calls.clone() }) as Box<dyn Reader>)
    });
    let n = stems().len();

    let first = ingest(&paths(&data), &con, None, &mut readers, |_: Progress| {}, &no_cancel()).unwrap();
    assert_eq!(first.unsupported_aspect, n);
    assert_eq!(calls.get(), n);
    let entries: Vec<PathBuf> = fs::read_dir(data.join("ocr_cache")).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(entries.len(), n, "覚えた記録の数");
    for entry in &entries {
        assert_eq!(fs::read_to_string(entry).unwrap(), r#"{"version":1,"unsupported":true,"window":true}"#);
    }

    // 2 回目は OCR を準備しない(no_ocr は作られたら失敗する)が、数は同じ
    let second = ingest(&paths(&data), &con, None, &mut no_ocr(), |_: Progress| {}, &no_cancel()).unwrap();
    assert_eq!(second.unsupported_aspect, n);
    assert_eq!(second.ocr_read, 0);
    assert_eq!(calls.get(), n, "2 回目は読み直さない");
    assert!(second.warnings.is_empty(), "{:?}", second.warnings);
}

/// OCR を作れなかったら、取り込み元の候補ごとに作り直さず、最初の理由で 1 回だけ止まる。
#[test]
fn a_failing_engine_is_made_once_and_stops_the_import() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    let src = t.path().join("usb").join("PS5");
    for name in ["a.png", "b.png", "c.png"] {
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join(name), name.as_bytes()).unwrap();
    }
    let con = db::connect(&data.join("wrc.db")).unwrap();
    let makes = Rc::new(Cell::new(0));
    let mut readers = Readers::new({
        let makes = makes.clone();
        move || {
            makes.set(makes.get() + 1);
            bail!("ONNX Runtime を読めません")
        }
    });

    let err = ingest(&paths(&data), &con, Some(&src), &mut readers, |_: Progress| {}, &no_cancel())
        .expect_err("OCR を準備できないので止まる");
    assert!(err.to_string().contains("ONNX Runtime を読めません"), "{err}");
    assert_eq!(makes.get(), 1, "作れなかった OCR を候補ごとに作り直さない");
    assert_eq!(count_screenshot_runs(&con), 0);
}

/// 撮り方は data_dir/capture.json に覚え、次の取り込みで OCR を作るときに Reader に教える。
#[test]
fn capture_is_remembered_and_given_to_the_next_reader() {
    use std::cell::RefCell;
    use titanokorys_core::ingest::{load_capture, CAPTURE_FILE};
    use titanokorys_core::ocr::Capture;

    struct Remembering {
        given: Rc<RefCell<Vec<Option<Capture>>>>,
        capture: Option<Capture>,
    }
    impl Reader for Remembering {
        fn read_image(&mut self, path: &Path) -> Result<CacheData> {
            self.capture = Some(Capture::Window { size: [1366, 768], rect: [64, 23, 1239, 697] });
            FakeReader { calls: Rc::new(Cell::new(0)) }.read_image(path)
        }
        fn quick_header(&mut self, _path: &Path) -> Result<Option<Kind>> {
            Ok(Some(Kind::ResultsOther))
        }
        fn capture(&self) -> Option<Capture> {
            self.capture
        }
        fn set_capture(&mut self, capture: Option<Capture>) {
            self.given.borrow_mut().push(capture);
            self.capture = capture;
        }
    }
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    let con = db::connect(&{
        fs::create_dir_all(&data).unwrap();
        data.join("wrc.db")
    })
    .unwrap();
    let given = Rc::new(RefCell::new(Vec::new()));
    let make = |given: Rc<RefCell<Vec<Option<Capture>>>>| {
        Readers::new(move || Ok(Box::new(Remembering { given: given.clone(), capture: None }) as Box<dyn Reader>))
    };
    let src = write_images(&t.path().join("usb").join(WRC_FOLDER));
    ingest(&paths(&data), &con, Some(&src), &mut make(given.clone()), |_: Progress| {}, &no_cancel()).unwrap();
    let want = Capture::Window { size: [1366, 768], rect: [64, 23, 1239, 697] };
    assert_eq!(load_capture(&data.join(CAPTURE_FILE)), Some(want));
    assert_eq!(given.borrow().as_slice(), [None], "初めては覚えた撮り方が無い");

    // 2 回目: キャッシュを消して OCR を作らせると、覚えた撮り方が教えられる
    fs::remove_dir_all(data.join("ocr_cache")).unwrap();
    ingest(&paths(&data), &con, None, &mut make(given.clone()), |_: Progress| {}, &no_cancel()).unwrap();
    assert_eq!(given.borrow().as_slice(), [None, Some(want)]);
}
