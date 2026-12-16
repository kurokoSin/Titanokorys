mod common;

use std::path::Path;

use titanokorys_core::cars::{car_class, load_car_table, lookup_car, vehicle_car_name};
use titanokorys_core::screens::vehicle::{parse_vehicle, Vehicle};
use titanokorys_core::screens::{classify, Kind};

fn repo_table() -> Vec<titanokorys_core::cars::CarEntry> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cars.csv");
    load_car_table(&path).unwrap()
}

fn vehicle(car_names: &[&str], makers: &[&str], year: &str, manufacturer: &str, car: &str) -> Vehicle {
    Vehicle {
        manufacturer: Some(manufacturer.to_string()),
        year: Some(year.to_string()),
        car: Some(car.to_string()),
        car_names: car_names.iter().map(|s| s.to_string()).collect(),
        makers: makers.iter().map(|s| s.to_string()).collect(),
        ..Vehicle::default()
    }
}

#[test]
fn table_reads_all_rows_like_python() {
    assert_eq!(repo_table().len(), 103);
}

#[test]
fn lookup_car_matches_python() {
    let t = repo_table();
    let cases = [
        ("Toyota GR Yaris Rally1 HYBRID '24", "Toyota GR Yaris Rally1 HYBRID '24", "WRC"),
        ("Toyota GR Yaris Rally1 HYBRID 24", "Toyota GR Yaris Rally1 HYBRID '24", "WRC"),
        ("Toyota GR Yaris Rally2", "Toyota GR Yaris Rally2", "WRC2"),
        ("Fabia RS Rally2", "", ""),
        ("Skoda Fabia RS Rally2", "ŠKODA Fabia RS Rally2", "WRC2 / Rally2"),
        ("", "", ""),
        ("Unknown Car", "", ""),
    ];
    for (car, name, class) in cases {
        assert_eq!(lookup_car(car, &t), (name.to_string(), class.to_string()), "{car:?}");
    }
    assert_eq!(car_class("Skoda Fabia RS Rally2", &t), "WRC2 / Rally2");
    assert_eq!(car_class("Unknown Car", &t), "");
}

#[test]
fn vehicle_car_name_matches_python() {
    let t = repo_table();
    let cases = [
        (vehicle(&["WRX STI NR4"], &["SUBARU"], "2021", "SUBARU", "WRX STI NR4"), "SUBARU WRX STI NR4"),
        (vehicle(&["A110 1600 S"], &["Alpine"], "1971", "Alpine", "A110 1600 S"), "Alpine Renault A110 1600 S"),
        (
            vehicle(&["Rally1 HYBRID"], &["Toyota GR Yaris"], "2023", "Toyota GR Yaris", "Rally1 HYBRID"),
            "Toyota GR Yaris Rally1 HYBRID '23",
        ),
        (vehicle(&["Impreza 1995"], &["SUBARU"], "1994", "SUBARU", "Impreza 1995"), "SUBARU Impreza 1995"),
        (vehicle(&[], &[], "2019", "Ford", "Fiesta MK8 Rally4"), "Ford Fiesta MK8 Rally4"),
        (vehicle(&["Nope"], &["Nobody"], "2000", "Nobody", "Nope"), ""),
        (vehicle(&["Fabia RS Rally2"], &["Skoda"], "2016", "Skoda", "Fabia RS Rally2"), "ŠKODA Fabia RS Rally2"),
        (Vehicle::default(), ""),
    ];
    for (v, name) in cases {
        assert_eq!(vehicle_car_name(&v, &t), name, "{v:?}");
    }
}

#[test]
fn missing_table_is_empty_like_python() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/does-not-exist.csv");
    assert!(load_car_table(&p).unwrap().is_empty());
}

#[test]
fn bom_is_skipped_and_blank_car_rows_are_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("cars.csv");
    std::fs::write(&p, "\u{feff}class,car,content_pack\nWRC2,Toyota GR Yaris Rally2,\nWRC,,\n").unwrap();
    let t = load_car_table(&p).unwrap();
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].car, "Toyota GR Yaris Rally2");
    assert_eq!(t[0].class, "WRC2");
}

#[test]
fn vehicle_names_match_python_on_fixture_vehicle_screens() {
    let exp = common::expected();
    let t = repo_table();
    let mut n = 0;
    for s in common::fixture_shots().iter().filter(|s| classify(s) == Kind::Vehicle) {
        let v = parse_vehicle(s);
        assert_eq!(vehicle_car_name(&v, &t), exp["vehicle_names"][&s.name].as_str().unwrap(), "{}", s.name);
        n += 1;
    }
    assert_eq!(n, 4, "車両選択画面の fixture の数");
}
