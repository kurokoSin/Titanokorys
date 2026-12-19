//! 1 走の詳細(/run/<id>)と、メモの保存(POST)。Python 版 webapp.py の run_page と templates/run.html。
//! 同じステージ・同じ車の前後の走行、区間ごとの自己ベストとの比較、いちばん遅れた区間、コーナーの帯、元のスクショ。

use std::collections::HashMap;

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::charts::course::{corners, hazards, section_bounds, section_strip};
use crate::charts::fmt::py_float;
use crate::charts::runs::{load_runs, Run};
use crate::i18n::Tr;
use crate::runs::check_text;
use crate::charts::stats::{first_max_by, first_min_by, median};
use crate::router::{self, Ctx, Request};
use crate::store;
use crate::web::{self, filters};

/// 区間の「いちばん遅れた」と見なす遅れ(秒)。これ以下は差が無いとみなす(Python の 0.0005)。
const LOSS: f64 = 0.0005;

/// 画面の 1 走(v_runs の 1 行)。小数の書き方は Python の str(float) に合わせた文字で持つ。
#[derive(Serialize)]
pub struct RunView {
    pub id: i64,
    pub taken_at: String,
    pub mode: Option<String>,
    pub rally: Option<String>,
    pub country: Option<String>,
    pub stage: String,
    pub stage_ja: Option<String>,
    pub weather: Option<String>,
    /// 路面のコンディション(Dry / Wet / Snow)と Time of Day。分からなければ None(画面に行を出さない)
    pub surface_condition: Option<String>,
    pub time_of_day: Option<String>,
    pub surface: Option<String>,
    /// コースの距離(km。無いか 0 なら None)
    pub distance_km: Option<String>,
    pub elevation_m: Option<String>,
    pub car: Option<String>,
    pub car_class: Option<String>,
    pub year: Option<i64>,
    pub drivetrain: Option<String>,
    pub power_bhp: Option<i64>,
    pub weight_kg: Option<i64>,
    pub pos: Option<i64>,
    /// 'mm:ss.mmm'(リタイアは 'DNF' か画面の表示)
    pub time: String,
    pub time_sec: Option<f64>,
    pub retired: bool,
    pub penalty: Option<String>,
    pub diff: Option<String>,
    pub mark: Option<String>,
    pub theoretical_best: Option<String>,
    pub check: Option<String>,
    pub origin: String,
    pub memo: String,
    pub stale: bool,
    pub tcs: Option<i64>,
    pub abs: Option<i64>,
    pub stage_id: i64,
    pub car_id: Option<i64>,
    /// 平均時速の計算用の距離(km。画面には出さない)
    #[serde(skip)]
    distance: Option<f64>,
}

/// 区間の 1 行。
#[derive(Serialize)]
pub struct SplitView {
    pub n: i64,
    pub time: String,
    pub sec: f64,
    /// 区間ベスト(同じステージ・同じ車。リタイアの走行は入らない)
    pub best: Option<f64>,
    pub delta: Option<f64>,
    /// 遅れの横棒の長さ(%。いちばん大きい遅れを 100 とする)
    pub bar: f64,
    pub worst: bool,
    /// 自己ベストの走行との、この区間の通過時点での累積の差
    pub cum: Option<f64>,
    /// コーナーの帯(SVG)。ペースノートが無いときは None
    pub strip: Option<String>,
    /// 区間の推定の距離(km)
    pub km: Option<[f64; 2]>,
}

/// 比べた自己ベストの走行(ref)。
#[derive(Serialize)]
pub struct RefView {
    pub n: i64,
    pub time: f64,
}

#[derive(Serialize)]
pub struct RunPage {
    pub run: RunView,
    pub splits: Vec<SplitView>,
    pub best: Option<f64>,
    pub nth: Option<usize>,
    pub count: usize,
    pub has_strip: bool,
    pub speed: Option<f64>,
    pub prev_id: Option<i64>,
    pub next_id: Option<i64>,
    #[serde(rename = "ref")]
    pub ref_: Option<RefView>,
    pub shots: Vec<String>,
    pub saved: String,
}

const RUN_COLS: &str = "id, taken_at, mode, rally, country, stage, stage_ja, weather, surface_condition, time_of_day, surface, distance_km, elevation_m, \
    car, car_class, year, drivetrain, power_bhp, weight_kg, pos, time, time_sec, retired, penalty, diff, mark, \
    theoretical_best, \"check\", origin, memo, stale, tcs, abs, stage_id, car_id, country_en";

/// 0 や無しは None、あれば Python の str(float) の書き方(距離と標高差)。
fn length_text(v: Option<f64>) -> Option<String> {
    v.filter(|x| *x != 0.0).map(py_float)
}

/// v_runs の 1 走を読む。無ければ None。
fn run_view(tr: Tr, con: &Connection, run_id: i64) -> Result<Option<RunView>> {
    let mut stmt = con.prepare(&format!("SELECT {RUN_COLS} FROM v_runs WHERE id = ?1"))?;
    let row = stmt
        .query_row([run_id], |r| {
            let distance: Option<f64> = r.get("distance_km")?;
            let elevation: Option<f64> = r.get("elevation_m")?;
            Ok(RunView {
                id: r.get("id")?,
                taken_at: r.get("taken_at")?,
                mode: r.get("mode")?,
                rally: r.get("rally")?,
                country: web::country_name(tr, r.get("country")?, r.get("country_en")?),
                stage: r.get("stage")?,
                stage_ja: r.get("stage_ja")?,
                weather: r.get("weather")?,
                surface_condition: r.get("surface_condition")?,
                time_of_day: r.get("time_of_day")?,
                surface: r.get("surface")?,
                distance_km: length_text(distance),
                elevation_m: length_text(elevation),
                car: r.get("car")?,
                car_class: r.get("car_class")?,
                year: r.get("year")?,
                drivetrain: r.get("drivetrain")?,
                power_bhp: r.get("power_bhp")?,
                weight_kg: r.get("weight_kg")?,
                pos: r.get("pos")?,
                time: r.get("time")?,
                time_sec: r.get("time_sec")?,
                retired: r.get::<_, Option<i64>>("retired")?.unwrap_or(0) != 0,
                penalty: r.get("penalty")?,
                diff: r.get("diff")?,
                mark: r.get("mark")?,
                theoretical_best: r.get("theoretical_best")?,
                check: r.get::<_, Option<String>>("check")?.map(|c| check_text(tr, &c)),
                origin: r.get("origin")?,
                memo: r.get("memo")?,
                stale: r.get::<_, Option<i64>>("stale")?.unwrap_or(0) != 0,
                tcs: r.get("tcs")?,
                abs: r.get("abs")?,
                stage_id: r.get("stage_id")?,
                car_id: r.get("car_id")?,
                distance,
            })
        })
        .optional()?;
    Ok(row)
}

/// 1 走の画面を描く。走行が無ければ None(404)。saved は ?saved= の値(保存した直後の表示)。
pub fn page(ctx: &Ctx, req: &Request, run_id: i64) -> Result<Option<String>> {
    let con = ctx.con;
    let Some(run) = run_view(Tr(ctx.lang), con, run_id)? else { return Ok(None) };

    // 同じステージ・同じ車の走行(古い順。stale は除く)。前後の走行への移動に使う
    let same: Vec<i64> = {
        let mut stmt = con.prepare("SELECT id FROM v_runs WHERE stage_id = ?1 AND car_id IS ?2 AND stale = 0 ORDER BY taken_at")?;
        let ids = stmt.query_map((run.stage_id, run.car_id), |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        ids
    };
    let best = web::best_times(con)?
        .into_iter()
        .find(|((stage, car), _)| *stage == run.stage && *car == run.car)
        .and_then(|(_, best)| best);

    // 区間ごとの自己ベスト(同じステージ・同じ車)。区間の数に上限は無いので splits 表から直接読む
    let best_split: HashMap<i64, f64> = {
        let mut stmt = con.prepare(
            "SELECT sp.n, MIN(sp.time_ms) AS best FROM splits sp JOIN runs r ON r.id = sp.run_id \
             WHERE r.stage_id = ?1 AND r.car_id IS ?2 AND r.stale = 0 AND r.retired = 0 GROUP BY sp.n",
        )?;
        let rows = stmt.query_map((run.stage_id, run.car_id), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        rows.map(|row| row.map(|(n, ms)| (n, ms as f64 / 1000.0))).collect::<rusqlite::Result<HashMap<_, _>>>()?
    };
    let mut splits: Vec<SplitView> = {
        let mut stmt = con.prepare("SELECT n, time_ms FROM splits WHERE run_id = ?1 ORDER BY n")?;
        let rows = stmt.query_map([run_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        rows.map(|row| row.map(|(n, ms)| split_view(n, ms, best_split.get(&n).copied())))
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    // いちばん遅れた区間(同じなら先の区間。Python の max と同じ)と、遅れの横棒の割合
    let losses: Vec<usize> = (0..splits.len()).filter(|&i| splits[i].delta.is_some_and(|d| d > LOSS)).collect();
    if let Some(&worst) = first_max_by(&losses, |&i| splits[i].delta.unwrap_or(0.0)) {
        splits[worst].worst = true;
    }
    let mx = losses.iter().map(|&i| splits[i].delta.unwrap_or(0.0)).fold(0.0, f64::max);
    for s in splits.iter_mut() {
        if let Some(d) = s.delta.filter(|d| *d > LOSS && mx != 0.0) {
            s.bar = d / mx * 100.0;
        }
    }

    // 自己ベストの走行(全区間がそろった中で最速)と比べた、通過時点での累積の差
    let a_runs: Vec<Run> = load_runs(con, run.stage_id, run.car_id)?.into_iter().filter(|r| r.complete).collect();
    let reference = first_min_by(&a_runs, |r| r.time).cloned();
    let mut ref_view = None;
    if let Some(rf) = reference.as_ref().filter(|rf| rf.id != run_id) {
        if splits.iter().all(|s| rf.splits.contains_key(&s.n)) {
            let mut acc = 0.0;
            for s in splits.iter_mut() {
                acc += s.sec - rf.splits[&s.n];
                s.cum = Some(acc);
            }
            if !splits.is_empty() {
                ref_view = Some(RefView { n: rf.n, time: rf.time });
            }
        }
    }

    // 各区間のコーナーの帯(縦向き)。区間の距離は、全区間そろった走行の区間タイムの中央値の比から推定する
    let notes: Vec<(f64, String)> = {
        let mut stmt = con.prepare("SELECT km, note FROM pacenotes WHERE stage_id = ?1 ORDER BY seq")?;
        let rows = stmt.query_map([run.stage_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let cs = corners(&notes);
    let hz = hazards(&notes);
    let has_strip = !cs.is_empty() && !splits.is_empty();
    if has_strip {
        let ns: Vec<i64> = splits.iter().map(|s| s.n).collect();
        let full: Vec<&Run> = a_runs
            .iter()
            .filter(|r| ns.iter().all(|k| r.splits.contains_key(k)) && r.splits.len() == ns.len())
            .collect();
        let times: Vec<(i64, f64)> = if full.len() >= 2 {
            ns.iter()
                .map(|&k| (k, median(&full.iter().map(|r| r.splits[&k]).collect::<Vec<f64>>())))
                .collect()
        } else {
            splits.iter().map(|s| (s.n, s.sec)).collect()
        };
        let total_km = run.distance.filter(|d| *d != 0.0).unwrap_or(notes[notes.len() - 1].0);
        let bounds = section_bounds(&times, total_km);
        for s in splits.iter_mut() {
            let (a, b) = bounds.iter().find(|(k, _)| *k == s.n).map(|(_, ab)| *ab).expect("区間の範囲がある");
            s.strip = Some(section_strip(Tr(ctx.lang), &cs, a, b, total_km, &hz));
            s.km = Some([a, b]);
        }
    }

    let nth = same.iter().position(|&id| id == run_id).map(|i| i + 1);
    let page = RunPage {
        best,
        nth,
        count: same.len(),
        has_strip,
        speed: web::avg_speed(run.distance, run.time_sec, run.penalty.as_deref()),
        prev_id: nth.filter(|&n| n > 1).map(|n| same[n - 2]),
        next_id: nth.filter(|&n| n < same.len()).map(|n| same[n]),
        ref_: ref_view,
        shots: shots_of(con, run_id)?,
        saved: web::arg(req, "saved"),
        splits,
        run,
    };
    Ok(Some(web::render(ctx, req, "run.html", "run_page", &page)?))
}

/// 区間の 1 行(タイムは ms。区間ベストとの差を付ける)。
fn split_view(n: i64, time_ms: i64, best: Option<f64>) -> SplitView {
    let sec = time_ms as f64 / 1000.0;
    SplitView {
        n,
        time: filters::laptime(Some(sec)),
        sec,
        best,
        delta: best.map(|b| sec - b),
        bar: 0.0,
        worst: false,
        cum: None,
        strip: None,
        km: None,
    }
}

/// 走行の元のスクショの名前(名前の順)。
fn shots_of(con: &Connection, run_id: i64) -> Result<Vec<String>> {
    let mut stmt = con.prepare("SELECT filename FROM shots WHERE run_id = ?1 ORDER BY filename")?;
    let names = stmt.query_map([run_id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(names)
}

/// POST のメモを保存する。走行が無ければ false(Python 版の db.set_memo と abort(404))。
pub fn save_memo(ctx: &Ctx, req: &Request, run_id: i64) -> Result<bool> {
    let exists: bool = ctx
        .con
        .query_row("SELECT COUNT(*) FROM v_runs WHERE id = ?1", [run_id], |r| r.get::<_, i64>(0))
        .map(|n| n > 0)?;
    if !exists {
        return Ok(false);
    }
    let memo = router::form_value(&req.body, "memo").unwrap_or_default();
    store::set_memo(ctx.con, run_id, &memo)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_text_matches_python_float_and_hides_zero() {
        assert_eq!(length_text(Some(12.0)).as_deref(), Some("12.0"));
        assert_eq!(length_text(Some(3.25)).as_deref(), Some("3.25"));
        assert_eq!(length_text(Some(0.0)), None);
        assert_eq!(length_text(None), None);
    }
}
