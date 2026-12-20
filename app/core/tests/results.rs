mod common;

use titanokorys_core::screens::classify;
use titanokorys_core::screens::results::parse_results;

#[test]
fn parse_results_matches_python_on_every_results_screen() {
    let exp = common::expected();
    let mut n = 0;
    for s in common::fixture_shots().iter().filter(|s| {
        matches!(classify(s).as_str(), "standings" | "splits" | "results_other")
    }) {
        let got = serde_json::to_value(parse_results(s, None)).unwrap();
        assert_eq!(got, exp["results"][&s.name], "{}", s.name);
        n += 1;
    }
    assert_eq!(n, 29, "結果画面の fixture の数(STANDINGS 13 + SPLITS 16)");
}

#[test]
fn band_weather_ocr_noise_snaps_to_known_names() {
    use titanokorys_core::screens::results::{snap_weather, split_title};
    let words = |ws: &[&str]| ws.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    // 実データの読み違い(Mangapai の id 547・548・550)
    assert_eq!(split_title(&words(&["Mangapai |", "Partly 0 Cloudy"]), None).1, "Partly Cloudy");
    assert_eq!(split_title(&words(&["Mangapai |", "Partly C loudy"]), None).1, "Partly Cloudy");
    assert_eq!(snap_weather("partly cloudy"), "Partly Cloudy", "大小の違い");
    assert_eq!(snap_weather("Heavy Rai n"), "Heavy Rain");
    assert_eq!(snap_weather("Overcast"), "Overcast");
    assert_eq!(snap_weather("Dry"), "Dry", "帯に出る路面の状態はそのまま");
    assert_eq!(snap_weather(""), "");
    // 短い名前は 1 文字違いでも丸めない(Rain と Main、Fog と Foo など取り違えるため)
    assert_eq!(snap_weather("Rainx"), "Rainx");
    assert_eq!(snap_weather("Something Else"), "Something Else", "遠いものは読んだまま");
}
