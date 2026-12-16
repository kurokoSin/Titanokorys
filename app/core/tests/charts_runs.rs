//! 分析に使う走行の読み込み(charts::runs)。全走行をまとめて読む load_all_runs が、
//! ステージ・車ごとに読む load_runs と同じ結果になることを、公開のテスト用 DB で確かめる。

#[path = "common/pages.rs"]
mod pages;

use titanokorys_core::charts::runs::{load_all_runs, load_runs};
use titanokorys_core::db;

#[test]
fn load_all_runs_matches_load_runs_per_stage_and_car() {
    let t = tempfile::tempdir().unwrap();
    let path = pages::build_db(t.path());
    let con = db::connect(&path).unwrap();
    let all = load_all_runs(&con).unwrap();
    // 公開の DB: 30 走のうち、リタイア 1 走を除く 29 走が分析に入る
    let total: usize = all.values().map(Vec::len).sum();
    assert_eq!(total, 29);
    for ((stage, car), runs) in &all {
        let one = load_runs(&con, *stage, *car).unwrap();
        assert_eq!(one.len(), runs.len(), "stage {stage} car {car:?}");
        for (a, b) in one.iter().zip(runs) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.n, b.n);
            assert_eq!(a.complete, b.complete);
            assert_eq!(a.splits, b.splits);
        }
    }
    // Vellavere の Toyota は 12 走(n は 1 から古い順)
    let vellavere: i64 = con.query_row("SELECT id FROM stages WHERE name = 'Vellavere'", [], |r| r.get(0)).unwrap();
    let toyota: i64 = con
        .query_row("SELECT id FROM cars WHERE name = 'Toyota GR Yaris Rally1 HYBRID ''24'", [], |r| r.get(0))
        .unwrap();
    let runs = &all[&(vellavere, Some(toyota))];
    assert_eq!(runs.len(), 12);
    assert_eq!(runs.last().map(|r| r.n), Some(12));
}
