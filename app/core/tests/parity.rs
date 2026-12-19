//! 作者の実データ(private/)で、キャッシュだけを使って Python 版と比べる。private/ が無ければ飛ばす。
//! OCR は呼ばない(キャッシュは全部ある。呼ばれたら失敗する Reader を使う)。
//! 画像は private/Screenshots へ symlink、キャッシュは一時フォルダへコピーする(private には書かない)。
//! symlink を使うので Unix だけで動く。
#![cfg(unix)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use anyhow::bail;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use titanokorys_core::cars::load_car_table;
use titanokorys_core::db;
use titanokorys_core::ingest::{ingest, read_shots, Paths, Progress, Readers, Report};
use titanokorys_core::runs::{build_runs, collect_vehicles, Run, VehicleSpec, SPEC_KEYS};

/// 比べる走行の項目(Python 版の run のキー。time_sec は比べない)。
fn run_keys() -> Vec<String> {
    let mut keys: Vec<String> = [
        "taken_at", "mode", "stage", "weather", "car", "driver", "time", "pos", "penalty", "diff", "mark",
        "theoretical_best", "surface", "distance_km", "elevation_m", "rally", "manufacturer", "year",
        "drivetrain", "power_bhp", "engine_cc", "cylinders", "weight_kg", "car_class", "retired", "check",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    keys.extend((1..=40).map(|n| format!("split{n}")));
    keys
}

/// Python の値を比べる形にする。null と "" は同じ(どちらも空)。
fn py_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(other) => panic!("比べられない値: {other}"),
    }
}

/// 作者の実データの場所。無ければ None(テストは飛ばす)。
fn private_dir() -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../private");
    let needed = ["Screenshots", "ocr_cache", "expected_real.json", "wrc.db"];
    if needed.iter().all(|n| p.join(n).exists()) {
        Some(p)
    } else {
        eprintln!("skip: private/ が無いので作者の実データの答え合わせを飛ばします");
        None
    }
}

/// 一時のアプリのデータを作る。screenshots は private の画像へ symlink、ocr_cache はコピー。
fn mirror(private: &Path, data: &Path) {
    fs::create_dir_all(data.join("ocr_cache")).unwrap();
    std::os::unix::fs::symlink(private.join("Screenshots"), data.join("screenshots")).unwrap();
    for e in fs::read_dir(private.join("ocr_cache")).unwrap() {
        let e = e.unwrap();
        fs::copy(e.path(), data.join("ocr_cache").join(e.file_name())).unwrap();
    }
}

fn repo_table() -> Vec<titanokorys_core::cars::CarEntry> {
    load_car_table(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cars.csv")).unwrap()
}

fn read_expected(private: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(private.join("expected_real.json")).unwrap()).unwrap()
}

/// OCR を呼んだら失敗する Reader の作り方。
fn no_ocr<'a>() -> Readers<'a> {
    Readers::new(|| bail!("実データの答え合わせで OCR を呼んではいけない(キャッシュが全部あるはず)"))
}

/// Python 版に無い、サービスエリアの天気アイコンや STAGES 画面のカードから入る天気(Clubs・クイックプレイの走行。帯に天気が無い)。
/// 走行の日時と天気。作者の画像を目で見て確かめた値(2026-12-19)。
const ICON_WEATHER: &[(&str, &str)] = &[
    ("2026-12-10 21:58:05", "Cloudy"),
    ("2026-12-10 22:15:03", "Clear"),
    ("2026-12-12 20:01:21", "Clear"),
    ("2026-12-12 20:57:08", "Clear"),
    ("2026-12-12 21:52:00", "Clear"),
    ("2026-12-12 22:02:19", "Heavy Rain"),
    ("2026-12-12 22:08:48", "Light Rain"), // QUICK PLAY / STAGES 画面のカード(21:14)
    ("2026-12-15 01:36:49", "Cloudy"),
    ("2026-12-15 01:46:20", "Cloudy"),
];

/// Python 版の値。天気アイコンの分だけ、Rust 版で入る値に置き換える。
fn want_with_icon_weather(taken_at: &str, key: &str, python: String) -> String {
    match ICON_WEATHER.iter().find(|(t, _)| *t == taken_at) {
        Some((_, w)) if key == "weather" && python.is_empty() => w.to_string(),
        _ => python,
    }
}

fn assert_run_matches(actual: &Run, expected: &Value) {
    let obj = expected.as_object().expect("run は object");
    let label = py_text(obj.get("taken_at"));
    for key in run_keys() {
        let want = want_with_icon_weather(&label, &key, py_text(obj.get(&key)));
        let got = actual.field(&key).unwrap_or_default();
        assert_eq!(got, want, "走行 {label} の {key}");
    }
    let want_shots: Vec<String> =
        obj["shots"].as_array().expect("shots は配列").iter().map(|s| s.as_str().unwrap().to_string()).collect();
    assert_eq!(actual.shots, want_shots, "走行 {label} の shots");
}

fn assert_vehicle_matches(actual: &VehicleSpec, expected: &Value) {
    let obj = expected.as_object().unwrap();
    let mut keys = vec!["car"];
    keys.extend(SPEC_KEYS);
    for key in keys {
        assert_eq!(actual.field(key).unwrap_or_default(), py_text(obj.get(key)), "車 {} の {key}", py_text(obj.get("car")));
    }
}

#[test]
fn build_runs_matches_python_on_real_caches() {
    let Some(private) = private_dir() else { return };
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    mirror(&private, &data);

    let mut readers = no_ocr();
    let mut report = Report::default();
    let shots = read_shots(&data, &mut readers, &mut report, &mut |_: Progress| {}, &AtomicBool::new(false)).unwrap();
    assert_eq!(report.ocr_read, 0);
    assert_eq!(report.unsupported_aspect, 0);

    let table = repo_table();
    let (runs, warnings) = build_runs(&shots, &table);
    let (vehicles, vehicle_warnings) = collect_vehicles(&shots, &table);

    let expected = read_expected(&private);
    let want_runs = expected["runs"].as_array().unwrap();
    assert_eq!(runs.len(), want_runs.len(), "走行の件数");
    for (actual, want) in runs.iter().zip(want_runs) {
        assert_run_matches(actual, want);
    }
    let want_warnings: Vec<String> =
        expected["warnings"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect();
    let warnings: Vec<String> = warnings.iter().map(|w| w.text(titanokorys_core::i18n::Tr(titanokorys_core::settings::Lang::Ja))).collect();
    assert_eq!(warnings, want_warnings, "走行の注意");

    let want_vehicles = expected["vehicles"].as_array().unwrap();
    assert_eq!(vehicles.len(), want_vehicles.len(), "車の台数");
    for (actual, want) in vehicles.iter().zip(want_vehicles) {
        assert_vehicle_matches(actual, want);
    }
    let want_vwarnings: Vec<String> = expected["vehicle_warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap().to_string())
        .collect();
    let vehicle_warnings: Vec<String> = vehicle_warnings.iter().map(|w| w.text(titanokorys_core::i18n::Tr(titanokorys_core::settings::Lang::Ja))).collect();
    assert_eq!(vehicle_warnings, want_vwarnings, "車の注意");
}

/// v_runs の、答え合わせに使う列(run_key と、比べる項目)。
const VIEW_COLS: &[&str] = &[
    "time", "penalty", "pos", "split1", "split2", "split3", "split4", "split5", "split6", "split7", "split8",
    "split9", "split10", "split11", "split12", "split13", "split14", "split15", "split16", "car", "stage", "check",
    "retired", "mode", "weather",
];

/// スクショ由来で、消されていない走行の v_runs を run_key ごとに読む(値は文字列。NULL は None)。
fn screenshot_rows(con: &Connection) -> BTreeMap<String, Vec<Option<String>>> {
    let cols: Vec<String> = VIEW_COLS.iter().map(|c| format!("CAST(\"{c}\" AS TEXT)")).collect();
    let sql = format!(
        "SELECT run_key, {} FROM v_runs WHERE origin = 'screenshot' AND stale = 0",
        cols.join(", ")
    );
    let mut stmt = con.prepare(&sql).unwrap();
    let rows = stmt
        .query_map([], |r| {
            let key: String = r.get(0)?;
            let values = (1..=VIEW_COLS.len()).map(|i| r.get::<_, Option<String>>(i)).collect::<rusqlite::Result<Vec<_>>>()?;
            Ok((key, values))
        })
        .unwrap();
    rows.map(|r| r.unwrap()).collect()
}

#[test]
fn ingest_database_matches_python_database_on_real_caches() {
    let Some(private) = private_dir() else { return };
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("app");
    mirror(&private, &data);
    let con = db::connect(&data.join("wrc.db")).unwrap();
    let paths = Paths {
        data_dir: data.clone(),
        models_dir: data.join("no-models"),
        ort_lib: data.join("no-ort"),
        master_dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"),
    };

    let report = ingest(&paths, &con, None, &mut no_ocr(), |_: Progress| {}, &AtomicBool::new(false)).unwrap();
    assert_eq!(report.ocr_read, 0);

    let expected_count = read_expected(&private)["runs"].as_array().unwrap().len();
    assert_eq!(report.added_runs.len(), expected_count, "新しく入った走行の数");

    let py = Connection::open_with_flags(private.join("wrc.db"), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let want = screenshot_rows(&py);
    let got = screenshot_rows(&con);
    assert_eq!(want.len(), expected_count, "Python 版の DB のスクショ由来の走行数");
    assert_eq!(got.keys().collect::<Vec<_>>(), want.keys().collect::<Vec<_>>(), "走行の一覧(run_key)");

    let mut mismatches = Vec::new();
    for (key, want_row) in &want {
        let got_row = &got[key];
        let taken_at = key.split('|').next().unwrap_or("");
        for (i, col) in VIEW_COLS.iter().enumerate() {
            let want_value = match &want_row[i] {
                None if *col == "weather" => Some(want_with_icon_weather(taken_at, col, String::new())).filter(|w| !w.is_empty()),
                v => v.clone(),
            };
            if got_row[i] != want_value {
                mismatches.push(format!("{key} の {col}: Rust={:?} Python={:?}", got_row[i], want_row[i]));
            }
        }
    }
    assert!(mismatches.is_empty(), "DB の食い違い {} 件:\n{}", mismatches.len(), mismatches.join("\n"));
}
