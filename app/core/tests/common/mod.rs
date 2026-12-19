//! テストの共通部品: 公開の fixture(Python 版のキャッシュ)を Shot にし、Python 版の結果と比べる。

use std::path::{Path, PathBuf};

use titanokorys_core::shot::{self, Shot};

/// 公開の fixture のキャッシュを名前順に読み、Python 版と同じ名前(EA SPORTS™ WRC_<stem>.png)の Shot にする。
pub fn fixture_shots() -> Vec<Shot> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ocr");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("fixture のフォルダ")
        .map(|e| e.expect("fixture の項目").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| {
            let stem = p.file_stem().and_then(|s| s.to_str()).expect("fixture の名前");
            let name = format!("EA SPORTS™ WRC_{stem}.png");
            let (taken_at, _) = shot::taken_at_from_name(&name).expect("fixture の名前には日時がある");
            let data = shot::load_cache(p).and_then(shot::CacheEntry::into_data).expect("fixture のキャッシュ");
            Shot {
                name,
                taken_at,
                boxes: data.boxes,
                left_strip: data.left_strip,
                spec_boxes: data.spec_boxes.unwrap_or_default(),
                name_boxes: data.name_boxes.unwrap_or_default(),
                source: data.source,
                weather_icon: data.weather_icon.unwrap_or_default(),
                condition_icon: data.condition_icon.unwrap_or_default(),
                cards: data.cards.unwrap_or_default(),
            }
        })
        .collect()
}

/// Python 版の判定の結果(tests/fixtures/expected_fixture.json)。
pub fn expected() -> serde_json::Value {
    serde_json::from_str(include_str!("../fixtures/expected_fixture.json")).expect("expected_fixture.json")
}
