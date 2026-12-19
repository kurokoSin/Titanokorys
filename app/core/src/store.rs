//! 走行と車の諸元を DB に書く(Python 版 db.py の run_key / _stage_id / _car_id / save_runs / update_car_specs)。
//! v6 の違い: runs.source に走行の source('ps5' / 'pc')を入れる。pending_memos は v1 からの移行用なので移さない。

use std::collections::HashSet;
use std::str::FromStr;

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};

use crate::master::{class_id, is_builder, rally_id};
use crate::runs::{is_retired, Run, VehicleSpec};
use crate::shot::Source;
use crate::text::{norm_key, to_ms};

/// 保存の結果の内訳(Python 版 save_runs の戻り値)。added_keys は新しく入った走行の run_key。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveReport {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub stale_kept: usize,
    pub added_keys: Vec<String>,
}

/// 走行の識別子: 最初のスクショの撮影時刻 + ステージ(Python 版 run_key)。
pub fn run_key(run: &Run) -> String {
    format!("{}|{}", run.taken_at, norm_key(&run.stage))
}

/// 空でない文字列だけ Some(Python 版の `x or None`)。
fn nonempty(s: &str) -> Option<&str> {
    (!s.is_empty()).then_some(s)
}

/// 空なら None、読めなければ None(Python 版 _num)。
fn num<T: FromStr>(s: &str) -> Option<T> {
    nonempty(s)?.parse().ok()
}

fn source_str(source: Source) -> &'static str {
    match source {
        Source::Ps5 => "ps5",
        Source::Pc => "pc",
    }
}

/// 走行のステージ行の id を返す。無ければ作る。画面から分かった標高差・路面を書き足す(Python 版 _stage_id)。
fn stage_id(con: &Connection, run: &Run) -> Result<i64> {
    let key = norm_key(&run.stage);
    let found: Option<i64> = con
        .query_row("SELECT id FROM stages WHERE key = ?1", [&key], |r| r.get(0))
        .optional()?;
    let id = match found {
        Some(id) => id,
        None => {
            let rally = rally_id(con, nonempty(&run.rally), None, None)?;
            con.execute(
                "INSERT INTO stages (key, name, rally_id, length_km) VALUES (?1, ?2, ?3, ?4)",
                params![key, run.stage, rally, num::<f64>(&run.distance_km)],
            )?;
            con.last_insert_rowid()
        }
    };
    con.execute(
        "UPDATE stages SET surface_detail = COALESCE(?1, surface_detail), elevation_m = COALESCE(?2, elevation_m)
         WHERE id = ?3",
        params![nonempty(&run.surface), num::<f64>(&run.elevation_m), id],
    )?;
    Ok(id)
}

/// 走行の車の行の id を返す。無ければ作る(クラスも付ける)。車両選択画面の諸元を書き足す(Python 版 _car_id)。
fn car_id(con: &Connection, run: &Run) -> Result<Option<i64>> {
    if run.car.is_empty() {
        return Ok(None);
    }
    let key = norm_key(&run.car);
    let found: Option<i64> = con.query_row("SELECT id FROM cars WHERE key = ?1", [&key], |r| r.get(0)).optional()?;
    let id = match found {
        Some(id) => id,
        None => {
            con.execute("INSERT INTO cars (key, name) VALUES (?1, ?2)", params![key, run.car])?;
            let id = con.last_insert_rowid();
            for name in run.car_class.split(" / ").map(str::trim).filter(|s| !s.is_empty()) {
                let cid = class_id(con, name, 999)?;
                con.execute("INSERT OR IGNORE INTO car_classes VALUES (?1, ?2)", params![id, cid])?;
            }
            id
        }
    };
    con.execute(
        "UPDATE cars SET manufacturer = COALESCE(?1, manufacturer), year = COALESCE(?2, year),
           drivetrain = COALESCE(?3, drivetrain), power_bhp = COALESCE(?4, power_bhp),
           engine_cc = COALESCE(?5, engine_cc), cylinders = COALESCE(?6, cylinders),
           weight_kg = COALESCE(?7, weight_kg)
         WHERE id = ?8",
        params![
            nonempty(&run.manufacturer),
            num::<i64>(&run.year),
            nonempty(&run.drivetrain),
            num::<i64>(&run.power_bhp),
            num::<i64>(&run.engine_cc),
            num::<i64>(&run.cylinders),
            num::<i64>(&run.weight_kg),
            id
        ],
    )?;
    Ok(Some(id))
}

/// スクショから作った走行で DB を更新する(Python 版 save_runs)。
/// 同じ run_key の行は上書きし(メモは残す)、今回の走行に無いスクショ由来の行は、メモが無ければ消し、
/// メモがあれば stale = 1 で残す。CSV から取り込んだ行(origin = 'csv')は消さない。
pub fn save_runs(con: &Connection, runs: &[Run]) -> Result<SaveReport> {
    let tx = con.unchecked_transaction()?;
    let mut report = SaveReport::default();
    let mut keys: HashSet<String> = HashSet::new();
    for run in runs {
        let key = run_key(run);
        keys.insert(key.clone());
        let stage = stage_id(&tx, run)?;
        let car = car_id(&tx, run)?;
        let existed: bool = tx
            .query_row("SELECT COUNT(*) FROM runs WHERE run_key = ?1", [&key], |r| r.get::<_, i64>(0))?
            > 0;
        tx.execute(
            "INSERT INTO runs (run_key, taken_at, mode, stage_id, car_id, driver, weather, pos, time_ms,
               penalty_ms, diff_ms, mark, theoretical_best_ms, check_status, retired, source,
               surface_condition, time_of_day)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
             ON CONFLICT(run_key) DO UPDATE SET
               taken_at = excluded.taken_at, mode = excluded.mode, stage_id = excluded.stage_id,
               car_id = excluded.car_id, driver = excluded.driver, weather = excluded.weather,
               pos = excluded.pos, time_ms = excluded.time_ms, penalty_ms = excluded.penalty_ms,
               diff_ms = excluded.diff_ms, mark = excluded.mark,
               theoretical_best_ms = excluded.theoretical_best_ms, check_status = excluded.check_status,
               retired = excluded.retired, source = excluded.source,
               surface_condition = excluded.surface_condition, time_of_day = excluded.time_of_day, stale = 0",
            params![
                key,
                run.taken_at,
                nonempty(&run.mode),
                stage,
                car,
                nonempty(&run.driver),
                nonempty(&run.weather),
                num::<i64>(&run.pos),
                to_ms(&run.time),
                to_ms(&run.penalty),
                to_ms(&run.diff),
                nonempty(&run.mark),
                to_ms(&run.theoretical_best),
                nonempty(&run.check),
                is_retired(run) as i64,
                source_str(run.source),
                nonempty(&run.surface_condition),
                nonempty(&run.time_of_day),
            ],
        )?;
        let run_id: i64 = tx.query_row("SELECT id FROM runs WHERE run_key = ?1", [&key], |r| r.get(0))?;
        if existed {
            report.updated += 1;
        } else {
            report.added += 1;
            report.added_keys.push(key);
        }

        tx.execute("DELETE FROM splits WHERE run_id = ?1", [run_id])?;
        for (n, t) in &run.splits {
            // Python 版と同じく、0 ミリ秒の区間は入れない
            if let Some(ms) = to_ms(t).filter(|&ms| ms != 0) {
                tx.execute("INSERT INTO splits VALUES (?1, ?2, ?3)", params![run_id, n, ms])?;
            }
        }
        tx.execute("DELETE FROM shots WHERE run_id = ?1", [run_id])?;
        for shot in &run.shots {
            tx.execute("INSERT OR IGNORE INTO shots VALUES (?1, ?2)", params![run_id, shot])?;
        }
    }

    // スクショ由来の行だけが対象。CSV から取り込んだ過去の記録には元のスクショが無いので消さない
    let stale_candidates: Vec<(i64, String, String)> = {
        let mut stmt = tx.prepare("SELECT id, run_key, memo FROM runs WHERE origin = 'screenshot'")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for (id, key, memo) in stale_candidates {
        if keys.contains(&key) {
            continue;
        }
        if memo.is_empty() {
            tx.execute("DELETE FROM runs WHERE id = ?1", [id])?;
            report.removed += 1;
        } else {
            tx.execute("UPDATE runs SET stale = 1 WHERE id = ?1", [id])?;
            report.stale_kept += 1;
        }
    }
    tx.commit()?;
    Ok(report)
}

/// 車両選択画面から読んだ諸元を cars 表に書き足す(Python 版 update_car_specs)。
/// 読めた項目は新しい値で上書きし、読めなかった項目は残す。cars 表に無い車と Builder Vehicle は飛ばす。
/// 値が変わった車の数を返す。
pub fn update_car_specs(con: &Connection, vehicles: &[VehicleSpec]) -> Result<usize> {
    let tx = con.unchecked_transaction()?;
    let mut changed = 0;
    for v in vehicles {
        if is_builder(&v.car) {
            continue; // 組み立てた内容で諸元が変わるので、記録しない
        }
        let found: Option<CarSpecs> = tx
            .query_row(
                "SELECT id, manufacturer, year, drivetrain, power_bhp, engine_cc, cylinders, weight_kg
                 FROM cars WHERE key = ?1",
                [norm_key(&v.car)],
                |r| {
                    Ok(CarSpecs {
                        id: r.get(0)?,
                        manufacturer: r.get(1)?,
                        year: r.get(2)?,
                        drivetrain: r.get(3)?,
                        power_bhp: r.get(4)?,
                        engine_cc: r.get(5)?,
                        cylinders: r.get(6)?,
                        weight_kg: r.get(7)?,
                    })
                },
            )
            .optional()?;
        let Some(old) = found else { continue };
        let new = CarSpecs {
            id: old.id,
            manufacturer: nonempty(&v.manufacturer).map(str::to_string),
            year: num(&v.year),
            drivetrain: nonempty(&v.drivetrain).map(str::to_string),
            power_bhp: num(&v.power_bhp),
            engine_cc: num(&v.engine_cc),
            cylinders: num(&v.cylinders),
            weight_kg: num(&v.weight_kg),
        };
        if new.differs_from(&old) {
            // 読めなかった(None の)項目は COALESCE で今の値のまま
            tx.execute(
                "UPDATE cars SET manufacturer = COALESCE(?1, manufacturer), year = COALESCE(?2, year),
                   drivetrain = COALESCE(?3, drivetrain), power_bhp = COALESCE(?4, power_bhp),
                   engine_cc = COALESCE(?5, engine_cc), cylinders = COALESCE(?6, cylinders),
                   weight_kg = COALESCE(?7, weight_kg)
                 WHERE id = ?8",
                params![new.manufacturer, new.year, new.drivetrain, new.power_bhp, new.engine_cc, new.cylinders,
                        new.weight_kg, new.id],
            )?;
            changed += 1;
        }
    }
    tx.commit()?;
    Ok(changed)
}

/// cars 表の諸元 1 行(None = 空)。update_car_specs で、読めた値と今の値を比べるのに使う。
struct CarSpecs {
    id: i64,
    manufacturer: Option<String>,
    year: Option<i64>,
    drivetrain: Option<String>,
    power_bhp: Option<i64>,
    engine_cc: Option<i64>,
    cylinders: Option<i64>,
    weight_kg: Option<i64>,
}

impl CarSpecs {
    /// 読めた項目(Some)のうち、今の値と違うものが 1 つでもあるか。
    fn differs_from(&self, old: &CarSpecs) -> bool {
        fn changed<T: PartialEq>(new: &Option<T>, old: &Option<T>) -> bool {
            new.is_some() && new != old
        }
        changed(&self.manufacturer, &old.manufacturer)
            || changed(&self.year, &old.year)
            || changed(&self.drivetrain, &old.drivetrain)
            || changed(&self.power_bhp, &old.power_bhp)
            || changed(&self.engine_cc, &old.engine_cc)
            || changed(&self.cylinders, &old.cylinders)
            || changed(&self.weight_kg, &old.weight_kg)
    }
}

/// 走行のメモを保存する(Python 版 db.set_memo。前後の空白は取る)。走行が無ければ何もしない。
pub fn set_memo(con: &Connection, run_id: i64, memo: &str) -> Result<()> {
    con.execute("UPDATE runs SET memo = ?1 WHERE id = ?2", params![memo.trim(), run_id])?;
    Ok(())
}
