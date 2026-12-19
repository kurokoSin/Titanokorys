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

/// Clubs の結果画面の帯には天気が無い。直前のサービスエリア画面のアイコンの天気で埋める。
/// 帯に天気がある Time Trial は帯の文字のまま(アイコンは使わない)。
#[test]
fn clubs_weather_comes_from_the_service_area_icon() {
    let mut shots = common::fixture_shots();
    let set = |shots: &mut Vec<titanokorys_core::shot::Shot>, stem: &str, weather: &str| {
        let s = shots.iter_mut().find(|s| s.name.contains(stem)).expect(stem);
        s.weather_icon = titanokorys_core::icons::weather_template(weather).expect(weather);
    };
    set(&mut shots, "20261210215106", "Cloudy"); // Mikolajki(Clubs)のサービスエリア
    set(&mut shots, "20261210220355", "Clear"); // Col de Turini(Clubs)のサービスエリア
    set(&mut shots, "20261209225647", "Heavy Rain"); // Orewa(Time Trial、帯は Partly Cloudy)
    let (runs, _) = build_runs(&shots, &repo_table());
    let weather = |stage: &str| runs.iter().find(|r| r.stage == stage).map(|r| r.weather.clone()).expect(stage);
    assert_eq!(weather("Mikolajki"), "Cloudy");
    assert_eq!(weather("La Bollène-Vésubie - Col de Turini"), "Clear");
    assert_eq!(weather("Orewa"), "Partly Cloudy", "帯の文字を優先する");
    assert_eq!(weather("La Maïris"), "", "サービスエリアのアイコンが無ければ空のまま");
}

/// STAGES 画面(Clubs / QUICK PLAY のステージのカード)の Shot。見出しとカードの番号・名前・Time of Day の文字、
/// カードのアイコンの画素(見本)を持つ。カードは 1 枚ずつ (天気の丸の中心 x, 番号, 名前, Time of Day, 天気, 路面)。
fn stages_shot(at: &str, cards: &[(f64, u32, &str, &str, &str, &str)]) -> titanokorys_core::shot::Shot {
    use titanokorys_core::icons;
    use titanokorys_core::shot::OcrBox;
    let bx = |text: &str, x0: f64, y0: f64, x1: f64, y1: f64| OcrBox { text: text.into(), x0, y0, x1, y1, score: 0.9 };
    let mut boxes = vec![bx("QUICK PLAY", 0.054, 0.04, 0.13, 0.065), bx("STAGES", 0.054, 0.07, 0.13, 0.1)];
    let mut icons_ = Vec::new();
    for &(x, no, name, tod, weather, condition) in cards {
        boxes.push(bx(&format!("{no:02} {name}"), x - 0.19, 0.19, x - 0.05, 0.235));
        boxes.push(bx("Time of Day", x - 0.18, 0.765, x - 0.12, 0.785));
        boxes.push(bx(tod, x - 0.18, 0.785, x - 0.13, 0.81));
        icons_.push(icons::CardIcons {
            x,
            y: 0.306,
            weather: icons::weather_template(weather).unwrap(),
            condition: icons::condition_template(condition).unwrap(),
        });
    }
    let taken_at = chrono::NaiveDateTime::parse_from_str(at, "%Y-%m-%d %H:%M:%S").unwrap();
    titanokorys_core::shot::Shot {
        name: format!("EA SPORTS™ WRC_{}.png", taken_at.format("%Y%m%d%H%M%S")),
        taken_at,
        boxes,
        left_strip: vec![],
        spec_boxes: vec![],
        name_boxes: vec![],
        source: Default::default(),
        weather_icon: vec![],
        condition_icon: vec![],
        cards: icons_,
    }
}

/// Clubs の走行(Mikolajki、21:58)の前に撮った STAGES 画面のカードから、天気・路面のコンディション・Time of Day が入る。
/// 同じステージのカードが何枚かあって食い違う項目は入れない。12 時間より前のカードは使わない。
#[test]
fn stage_cards_fill_weather_condition_and_time_of_day() {
    let mut shots = common::fixture_shots();
    // Mikolajki: 21:40 に撮った画面。Time of Day は 2 枚のカードで食い違う(同じコースを 2 回走るイベント)
    shots.push(stages_shot(
        "2026-12-10 21:40:00",
        &[(0.47, 1, "Mikolajki", "Night", "Storm", "Wet"), (0.70, 2, "Mikołajki", "Dawn", "Storm", "Wet")],
    ));
    // Col de Turini(22:15 の走行)のカードは前の日のもの → 使わない
    shots.push(stages_shot("2026-12-09 20:00:00", &[(0.47, 1, "La Bollène-Vésubie - Col de Turini", "Dusk", "Overcast", "Dry")]));
    let (runs, _) = build_runs(&shots, &repo_table());
    let run = |stage: &str| runs.iter().find(|r| r.stage == stage).expect(stage);
    let m = run("Mikolajki");
    assert_eq!((m.weather.as_str(), m.surface_condition.as_str()), ("Storm", "Wet"));
    assert_eq!(m.time_of_day, "", "カードどうしで食い違う");
    let t = run("La Bollène-Vésubie - Col de Turini");
    assert_eq!((t.weather.as_str(), t.surface_condition.as_str(), t.time_of_day.as_str()), ("", "", ""));
    // 帯に天気がある Time Trial はカードを使わない(Orewa は帯の Partly Cloudy のまま)
    assert_eq!(run("Orewa").weather, "Partly Cloudy");
}
