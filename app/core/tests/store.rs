//! 走行の保存(store::save_runs)と車の諸元の更新(store::update_car_specs)を、DB の中身で確かめる。
//! 入力は公開の fixture から作った走行(runs::build_runs)。

#[allow(dead_code)] // store では expected を使わない
mod common;

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use titanokorys_core::cars::load_car_table;
use titanokorys_core::db;
use titanokorys_core::master::{self, MasterFiles};
use titanokorys_core::runs::{build_runs, collect_vehicles, Run, VehicleSpec};
use titanokorys_core::store::{run_key, save_runs, update_car_specs};

/// 空の DB を作り、data/ の表を同期する。
fn fresh_db(dir: &Path) -> Connection {
    let con = db::connect(&dir.join("wrc.db")).unwrap();
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    master::sync(&con, &MasterFiles::in_dir(&data)).unwrap();
    con
}

/// 公開の fixture の走行。
fn fixture_runs() -> Vec<Run> {
    let table = load_car_table(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cars.csv")).unwrap();
    build_runs(&common::fixture_shots(), &table).0
}

/// v_runs の 1 行を、Run::field と比べやすい文字列にする(列の名前 → 値。NULL は None)。
fn view_row(con: &Connection, key: &str) -> Vec<(String, Option<String>)> {
    let mut cols: Vec<String> = ["time", "penalty", "pos", "mark", "mode", "weather", "stage", "car", "check", "retired", "source", "driver"]
        .iter()
        .map(|c| c.to_string())
        .collect();
    cols.extend((1..=16).map(|n| format!("split{n}")));
    let sel: Vec<String> = cols.iter().map(|c| format!("CAST(\"{c}\" AS TEXT)")).collect();
    let sql = format!("SELECT {} FROM v_runs WHERE run_key = ?1", sel.join(", "));
    let mut stmt = con.prepare(&sql).unwrap();
    let row = stmt.query_row([key], |r| (0..cols.len()).map(|i| r.get::<_, Option<String>>(i)).collect::<Result<Vec<_>, _>>()).unwrap();
    cols.into_iter().zip(row).collect()
}

fn count(con: &Connection, sql: &str) -> i64 {
    con.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn saved_runs_read_back_as_built() {
    let dir = tempfile::tempdir().unwrap();
    let con = fresh_db(dir.path());
    let runs = fixture_runs();
    let report = save_runs(&con, &runs).unwrap();
    assert_eq!((report.added, report.updated, report.removed, report.stale_kept), (runs.len(), 0, 0, 0));
    assert_eq!(report.added_keys.len(), runs.len());

    let shown = count(&con, "SELECT COUNT(*) FROM v_runs WHERE origin = 'screenshot' AND stale = 0");
    assert_eq!(shown as usize, runs.len());

    for run in &runs {
        let key = run_key(run);
        let row = view_row(&con, &key);
        let get = |c: &str| row.iter().find(|(n, _)| n == c).unwrap().1.clone();
        let want = |k: &str| run.field(k);
        // 空の項目は DB でも NULL(v_runs の値は None)として比べる
        // ステージと車は表の正式な表記になる(OCR の表記ゆれは norm_key で同じとみなす)
        for c in ["stage", "car"] {
            let got = get(c).map(|g| titanokorys_core::text::norm_key(&g));
            assert_eq!(got, want(c).map(|w| titanokorys_core::text::norm_key(&w)), "走行 {key} の {c}");
        }
        for c in ["time", "penalty", "pos", "mark", "mode", "weather", "check", "source", "driver"] {
            let expected = if c == "source" {
                Some(if run.source == titanokorys_core::shot::Source::Pc { "pc" } else { "ps5" }.to_string())
            } else {
                want(c)
            };
            assert_eq!(get(c), expected, "走行 {key} の {c}");
        }
        assert_eq!(get("retired"), want("retired"), "走行 {key} の retired");
        for n in 1..=16 {
            assert_eq!(get(&format!("split{n}")), want(&format!("split{n}")), "走行 {key} の split{n}");
        }
    }
    let splits: i64 = count(&con, "SELECT COUNT(*) FROM splits");
    assert_eq!(splits as usize, runs.iter().map(|r| r.splits.len()).sum::<usize>());
}

#[test]
fn saving_the_same_runs_again_updates_them() {
    let dir = tempfile::tempdir().unwrap();
    let con = fresh_db(dir.path());
    let runs = fixture_runs();
    save_runs(&con, &runs).unwrap();
    let report = save_runs(&con, &runs).unwrap();
    assert_eq!((report.added, report.updated, report.removed, report.stale_kept), (0, runs.len(), 0, 0));
    assert!(report.added_keys.is_empty());
    assert_eq!(count(&con, "SELECT COUNT(*) FROM runs"), runs.len() as i64);
    assert_eq!(count(&con, "SELECT COUNT(*) FROM splits"), runs.iter().map(|r| r.splits.len() as i64).sum::<i64>());
}

#[test]
fn memo_keeps_a_run_as_stale_and_others_are_removed() {
    let dir = tempfile::tempdir().unwrap();
    let con = fresh_db(dir.path());
    let runs = fixture_runs();
    save_runs(&con, &runs).unwrap();
    let kept_key = run_key(&runs[0]);
    let removed_key = run_key(&runs[1]);
    con.execute("UPDATE runs SET memo = 'メモ' WHERE run_key = ?1", [&kept_key]).unwrap();

    let report = save_runs(&con, &runs[2..]).unwrap();
    assert_eq!((report.added, report.updated, report.removed, report.stale_kept), (0, runs.len() - 2, 1, 1));
    let stale: i64 = con.query_row("SELECT stale FROM runs WHERE run_key = ?1", [&kept_key], |r| r.get(0)).unwrap();
    assert_eq!(stale, 1);
    let memo: String = con.query_row("SELECT memo FROM runs WHERE run_key = ?1", [&kept_key], |r| r.get(0)).unwrap();
    assert_eq!(memo, "メモ");
    let gone: i64 = con.query_row("SELECT COUNT(*) FROM runs WHERE run_key = ?1", [&removed_key], |r| r.get(0)).unwrap();
    assert_eq!(gone, 0);
    // 区間も一緒に消える(外部キーの ON DELETE CASCADE)
    let orphan_splits: i64 = count(
        &con,
        "SELECT COUNT(*) FROM splits WHERE run_id NOT IN (SELECT id FROM runs)",
    );
    assert_eq!(orphan_splits, 0);

    // 次に同じ走行が来れば stale は 0 に戻る
    save_runs(&con, &runs).unwrap();
    let stale: i64 = con.query_row("SELECT stale FROM runs WHERE run_key = ?1", [&kept_key], |r| r.get(0)).unwrap();
    assert_eq!(stale, 0);
}

#[test]
fn csv_origin_rows_are_never_removed() {
    let dir = tempfile::tempdir().unwrap();
    let con = fresh_db(dir.path());
    save_runs(&con, &fixture_runs()).unwrap();
    con.execute(
        "INSERT INTO runs (run_key, taken_at, stage_id, origin)
         VALUES ('2026-01-01 00:00:00|orewa', '2026-01-01 00:00:00', (SELECT id FROM stages WHERE key = 'orewa'), 'csv')",
        [],
    )
    .unwrap();
    let report = save_runs(&con, &[]).unwrap();
    assert_eq!(report.removed, 11);
    assert_eq!(count(&con, "SELECT COUNT(*) FROM runs WHERE origin = 'csv'"), 1);
    assert_eq!(count(&con, "SELECT COUNT(*) FROM runs"), 1);
}

#[test]
fn update_car_specs_writes_only_read_values() {
    let dir = tempfile::tempdir().unwrap();
    let con = fresh_db(dir.path());
    let vehicle = |power: &str| VehicleSpec {
        car: "SUBARU WRX STI NR4".to_string(),
        manufacturer: "SUBARU".to_string(),
        power_bhp: power.to_string(),
        ..VehicleSpec::default()
    };
    // 読めなかった項目(空)は既存の値を残し、読めた項目だけ書く
    let year_before: Option<i64> = con
        .query_row("SELECT year FROM cars WHERE key = 'subaruwrxstinr4'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(update_car_specs(&con, &[vehicle("300")]).unwrap(), 1);
    let (power, year): (i64, Option<i64>) = con
        .query_row("SELECT power_bhp, year FROM cars WHERE key = 'subaruwrxstinr4'", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!(power, 300);
    assert_eq!(year, year_before, "読めなかった年式は書き換えない");
    // 同じ値なら変更は無い
    assert_eq!(update_car_specs(&con, &[vehicle("300")]).unwrap(), 0);
    // 表に無い車と Builder Vehicle は飛ばす
    let unknown = VehicleSpec { car: "Nonexistent Car".to_string(), power_bhp: "1".to_string(), ..VehicleSpec::default() };
    let builder = VehicleSpec { car: "WRC Builder Vehicle".to_string(), power_bhp: "999".to_string(), ..VehicleSpec::default() };
    assert_eq!(update_car_specs(&con, &[unknown, builder]).unwrap(), 0);
}

#[test]
fn collected_vehicles_are_stored_on_fixture() {
    let dir = tempfile::tempdir().unwrap();
    let con = fresh_db(dir.path());
    let table = load_car_table(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cars.csv")).unwrap();
    let (vehicles, _) = collect_vehicles(&common::fixture_shots(), &table);
    update_car_specs(&con, &vehicles).unwrap();
    let mut checked = 0;
    for v in &vehicles {
        let found: Option<(Option<i64>, Option<i64>)> = con
            .query_row(
                "SELECT power_bhp, weight_kg FROM cars WHERE key = ?1",
                [titanokorys_core::text::norm_key(&v.car)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .unwrap();
        if let Some((power, weight)) = found {
            checked += 1;
            assert_eq!(power, v.power_bhp.parse().ok().or(power), "{} の馬力", v.car);
            assert_eq!(weight, v.weight_kg.parse().ok().or(weight), "{} の重量", v.car);
        }
    }
    assert!(checked >= 1, "表に載っている車が 1 台以上ある");
}
