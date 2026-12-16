//! 分析に使う走行(Python 版 charts.Run・load_runs・load_all_runs)。
//! 区間の分析には、全区間がそろい合計がタイムと一致する走行(complete)だけを使う。

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use rusqlite::Connection;

use super::stats::{mode, py_sum};

/// 1 走。n は「このステージ・この車での何回目か」(古い順の 1 始まり)。
#[derive(Debug, Clone)]
pub struct Run {
    pub id: i64,
    pub n: i64,
    pub taken_at: String,
    /// 秒(ペナルティ込み)
    pub time: f64,
    pub penalty: f64,
    pub weather: Option<String>,
    pub mode: Option<String>,
    pub tcs: Option<i64>,
    pub abs: Option<i64>,
    /// 区間の番号 → 区間タイム(秒)
    pub splits: BTreeMap<i64, f64>,
    /// 全区間がそろい、合計がタイムと一致する
    pub complete: bool,
}

/// runs の 1 行(走行の基本の列)。
pub struct RunRow {
    pub id: i64,
    pub taken_at: String,
    pub time_ms: Option<i64>,
    pub penalty_ms: Option<i64>,
    pub weather: Option<String>,
    pub mode: Option<String>,
    pub tcs: Option<i64>,
    pub abs: Option<i64>,
}

/// 区間の 1 行: (走行の id, 区間の番号, 区間タイム ms)。
pub type SplitRow = (i64, i64, i64);

/// (ステージ, 車)ごとの走行(load_all_runs の結果)。
pub type RunsByCar = HashMap<(i64, Option<i64>), Vec<Run>>;

const RUN_SQL: &str = "SELECT r.id, r.taken_at, r.time_ms, r.penalty_ms, r.weather, r.mode, r.tcs, r.abs FROM runs r";

fn run_row(r: &rusqlite::Row) -> rusqlite::Result<RunRow> {
    Ok(RunRow {
        id: r.get(0)?,
        taken_at: r.get(1)?,
        time_ms: r.get(2)?,
        penalty_ms: r.get(3)?,
        weather: r.get(4)?,
        mode: r.get(5)?,
        tcs: r.get(6)?,
        abs: r.get(7)?,
    })
}

/// runs の行(古い順)と区間の行から Run の一覧を作る。complete も決める。
/// 最も多い区間数を「全区間の数」とし、それ以上に区間を持つ走行は(あれば)そのまま数える。
pub fn build_runs(rows: Vec<RunRow>, splits: &[SplitRow]) -> Vec<Run> {
    let mut runs: Vec<Run> = rows
        .into_iter()
        .filter_map(|r| {
            let time_ms = r.time_ms?;
            Some(Run {
                id: r.id,
                n: 0,
                taken_at: r.taken_at,
                time: time_ms as f64 / 1000.0,
                penalty: r.penalty_ms.unwrap_or(0) as f64 / 1000.0,
                weather: r.weather,
                mode: r.mode,
                tcs: r.tcs,
                abs: r.abs,
                splits: BTreeMap::new(),
                complete: false,
            })
        })
        .collect();
    for (i, r) in runs.iter_mut().enumerate() {
        r.n = i as i64 + 1;
    }
    let index: HashMap<i64, usize> = runs.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    for &(run_id, n, time_ms) in splits {
        if let Some(&i) = index.get(&run_id) {
            runs[i].splits.insert(n, time_ms as f64 / 1000.0);
        }
    }
    let counts: Vec<usize> = runs.iter().filter(|r| !r.splits.is_empty()).map(|r| r.splits.len()).collect();
    let n_splits = mode(&counts).unwrap_or(0) as i64;
    for r in &mut runs {
        let keys: Vec<i64> = r.splits.keys().copied().collect();
        let total: f64 = py_sum(r.splits.values().copied());
        r.complete = n_splits > 0
            && keys == (1..=n_splits).collect::<Vec<_>>()
            && (total - r.time).abs() < 0.01;
    }
    runs
}

/// あるステージ・ある車の走行(古い順)。リタイアとスクショ無しは分析に入れない。
/// car_id が None(車の無い走行)も、同じ条件で読む(SQL の IS)。
pub fn load_runs(con: &Connection, stage_id: i64, car_id: Option<i64>) -> Result<Vec<Run>> {
    let rows = {
        let mut stmt = con.prepare(&format!(
            "{RUN_SQL} WHERE r.stage_id = ?1 AND r.car_id IS ?2 AND r.stale = 0 AND r.retired = 0 ORDER BY r.taken_at, r.id"
        ))?;
        let rows = stmt.query_map((stage_id, car_id), run_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };
    let mut stmt = con.prepare(
        "SELECT sp.run_id, sp.n, sp.time_ms FROM splits sp JOIN runs r ON r.id = sp.run_id \
         WHERE r.stage_id = ?1 AND r.car_id IS ?2 AND r.stale = 0 AND r.retired = 0",
    )?;
    let splits = stmt
        .query_map((stage_id, car_id), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<SplitRow>>>()?;
    Ok(build_runs(rows, &splits))
}

/// 全ステージ・全車の走行を 2 回の問い合わせでまとめて読む。(stage_id, car_id) → load_runs と同じ一覧。
pub fn load_all_runs(con: &Connection) -> Result<RunsByCar> {
    let mut stmt = con.prepare(
        "SELECT r.id, r.taken_at, r.time_ms, r.penalty_ms, r.weather, r.mode, r.tcs, r.abs, r.stage_id, r.car_id \
         FROM runs r WHERE r.stale = 0 AND r.retired = 0 ORDER BY r.taken_at, r.id",
    )?;
    let mut groups: HashMap<(i64, Option<i64>), Vec<RunRow>> = HashMap::new();
    let mut group_of: HashMap<i64, (i64, Option<i64>)> = HashMap::new();
    let rows = stmt.query_map([], |r| Ok((run_row(r)?, r.get::<_, i64>(8)?, r.get::<_, Option<i64>>(9)?)))?;
    for row in rows {
        let (run, stage_id, car_id) = row?;
        group_of.insert(run.id, (stage_id, car_id));
        groups.entry((stage_id, car_id)).or_default().push(run);
    }
    drop(stmt);
    let mut sp_stmt = con.prepare(
        "SELECT sp.run_id, sp.n, sp.time_ms FROM splits sp JOIN runs r ON r.id = sp.run_id WHERE r.stale = 0 AND r.retired = 0",
    )?;
    let mut by_group: HashMap<(i64, Option<i64>), Vec<SplitRow>> = HashMap::new();
    for sp in sp_stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
        let sp = sp?;
        if let Some(key) = group_of.get(&sp.0) {
            by_group.entry(*key).or_default().push(sp);
        }
    }
    Ok(groups
        .into_iter()
        .map(|(key, rows)| {
            let splits = by_group.remove(&key).unwrap_or_default();
            (key, build_runs(rows, &splits))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: i64, ms: i64) -> RunRow {
        RunRow { id, taken_at: format!("2026-12-1{id} 10:00:00"), time_ms: Some(ms), penalty_ms: None, weather: None, mode: None, tcs: None, abs: None }
    }

    #[test]
    fn complete_needs_all_splits_and_the_total() {
        let rows = vec![row(1, 3000), row(2, 3000), row(3, 3000)];
        let splits = vec![(1, 1, 1000), (1, 2, 2000), (2, 1, 1000), (2, 2, 1500), (3, 1, 1000)];
        let runs = build_runs(rows, &splits);
        assert!(runs[0].complete);
        assert!(!runs[1].complete); // 合計が 2500 で、タイムの 3000 と合わない
        assert!(!runs[2].complete); // 区間が 1 つだけ
        assert_eq!(runs[0].n, 1);
        assert_eq!(runs[2].n, 3);
    }
}
