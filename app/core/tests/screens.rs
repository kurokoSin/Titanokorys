mod common;

use serde_json::json;
use titanokorys_core::screens::{classify, service, vehicle, Kind};

#[test]
fn classify_matches_python_on_every_fixture() {
    let exp = common::expected();
    let shots = common::fixture_shots();
    assert_eq!(shots.len(), exp["classify"].as_object().unwrap().len());
    for s in &shots {
        let want = exp["classify"][&s.name].as_str().unwrap();
        assert_eq!(classify(s).as_str(), want, "{}", s.name);
    }
}

#[test]
fn parse_vehicle_matches_python_on_every_vehicle_screen() {
    let exp = common::expected();
    let mut n = 0;
    for s in common::fixture_shots().iter().filter(|s| classify(s) == Kind::Vehicle) {
        let got = serde_json::to_value(vehicle::parse_vehicle(s)).unwrap();
        assert_eq!(got, exp["parsed"][&s.name], "{}", s.name);
        n += 1;
    }
    assert_eq!(n, 4, "車両選択画面の fixture の数");
}

#[test]
fn parse_service_matches_python_on_every_service_screen() {
    let exp = common::expected();
    let mut n = 0;
    for s in common::fixture_shots().iter().filter(|s| classify(s) == Kind::Service) {
        let got = serde_json::to_value(service::parse_service(s)).unwrap();
        assert_eq!(got, exp["parsed"][&s.name], "{}", s.name);
        n += 1;
    }
    assert_eq!(n, 7, "サービスエリア画面の fixture の数");
}

#[test]
fn parse_loading_matches_python_on_every_loading_screen() {
    let exp = common::expected();
    let mut n = 0;
    for s in common::fixture_shots().iter().filter(|s| classify(s) == Kind::Loading) {
        let got = service::parse_loading(s).map_or(json!({}), |r| json!({ "rally": r }));
        assert_eq!(got, exp["parsed"][&s.name], "{}", s.name);
        n += 1;
    }
    assert_eq!(n, 1, "ローディング画面の fixture の数");
}
