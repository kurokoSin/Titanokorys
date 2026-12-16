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
