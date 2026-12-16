//! 公開の fixture の Shot から build_runs / collect_vehicles を作り、Python 版の判定(expected_fixture.json)と比べる。

mod common;

use std::path::Path;

use serde_json::Value;
use titanokorys_core::cars::{load_car_table, CarEntry};
use titanokorys_core::runs::{build_runs, collect_vehicles, Run, VehicleSpec, SPEC_KEYS};

fn repo_table() -> Vec<CarEntry> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cars.csv");
    load_car_table(&path).unwrap()
}

/// 比べる走行の項目(Python 版の run のキー。time_sec と shots は別に比べる)。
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

fn assert_run_matches(actual: &Run, expected: &Value) {
    let obj = expected.as_object().expect("run は object");
    for key in run_keys() {
        let want = py_text(obj.get(&key));
        let got = actual.field(&key).unwrap_or_default();
        assert_eq!(got, want, "走行 {} の {key}", py_text(obj.get("taken_at")));
    }
    let want_shots: Vec<String> = obj["shots"]
        .as_array()
        .expect("shots は配列")
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    assert_eq!(actual.shots, want_shots, "走行 {} の shots", py_text(obj.get("taken_at")));
}

#[test]
fn build_runs_matches_python_on_fixture() {
    let expected = common::expected();
    let want = expected["runs"].as_array().unwrap();
    let (runs, warnings) = build_runs(&common::fixture_shots(), &repo_table());
    assert_eq!(runs.len(), want.len(), "走行の件数");
    for (actual, expected) in runs.iter().zip(want) {
        assert_run_matches(actual, expected);
    }
    let want_warnings: Vec<String> = expected["warnings"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect();
    let warnings: Vec<String> = warnings.iter().map(|w| w.text(titanokorys_core::i18n::Tr(titanokorys_core::settings::Lang::Ja))).collect();
    assert_eq!(warnings, want_warnings);
}

#[test]
fn collect_vehicles_matches_python_on_fixture() {
    let expected = common::expected();
    let want = expected["vehicles"].as_array().unwrap();
    let (vehicles, warnings) = collect_vehicles(&common::fixture_shots(), &repo_table());
    assert_eq!(vehicles.len(), want.len(), "車の台数");
    for (actual, expected) in vehicles.iter().zip(want) {
        assert_vehicle_matches(actual, expected);
    }
    let want_warnings: Vec<String> =
        expected["vehicle_warnings"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect();
    let warnings: Vec<String> = warnings.iter().map(|w| w.text(titanokorys_core::i18n::Tr(titanokorys_core::settings::Lang::Ja))).collect();
    assert_eq!(warnings, want_warnings);
}

fn assert_vehicle_matches(actual: &VehicleSpec, expected: &Value) {
    let obj = expected.as_object().unwrap();
    let mut keys = vec!["car"];
    keys.extend(SPEC_KEYS);
    for key in keys {
        assert_eq!(actual.field(key).unwrap_or_default(), py_text(obj.get(key)), "車 {} の {key}", py_text(obj.get("car")));
    }
}
