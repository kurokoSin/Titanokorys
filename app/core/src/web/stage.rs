//! ステージの画面(/stage/<name>?car=…)。Python 版 webapp.py の stage_page と templates/stage.html。
//! 車ごとの表(車の選択は ?car=)と、選んだ車の分析(推移・区間分析・安定性・条件別・全走行・ペースノート)。

use std::collections::HashMap;

use anyhow::Result;
use rusqlite::Connection;
use serde::Serialize;

use crate::charts::conditions::{condition_charts, verdict_conditions, ConditionChart};
use crate::charts::consistency::{histogram, split_box, stats, verdict_consistency, Histogram, SplitBox, Stats};
use crate::charts::course::{course_chart, CourseChart};
use crate::charts::fmt::py_float;
use crate::charts::runs as run_data;
use crate::charts::stats::py_sum;
use crate::charts::sections::{course_compare, heatmap, Compare, Heat};
use crate::charts::trend::{pb_history, speed_chart, time_chart, PbHistory, ProgressChart, TrendRun};
use crate::charts::verdict::{verdict_sections, verdict_trend, Verdict};
use crate::i18n::Tr;
use crate::db::MAX_SPLITS;
use crate::router::{Ctx, Request};
use crate::web;

/// 画面の 1 走(v_runs の列)。
#[derive(Serialize, Clone)]
pub struct StageRun {
    pub id: i64,
    pub taken_at: String,
    pub time: String,
    pub time_sec: Option<f64>,
    pub penalty: Option<String>,
    pub weather: Option<String>,
    pub car: Option<String>,
    pub car_class: Option<String>,
    pub car_id: Option<i64>,
    pub stage_id: i64,
    pub stage: String,
    pub distance_km: Option<f64>,
    pub retired: bool,
    pub stale: bool,
    pub stage_ja: Option<String>,
    pub rally: Option<String>,
    pub country: Option<String>,
    pub surface: Option<String>,
    /// この走行の車の自己ベスト(同じステージ・同じ車。記録のある走行の中での最速)
    pub best: Option<f64>,
    /// 自己ベストとの差(両方ある走行だけ)
    pub delta: Option<f64>,
    /// 区間タイム(v_runs の split1〜)。MAX_SPLITS まで
    pub splits: Vec<Option<String>>,
    /// 平均時速(km/h。距離が分からなければ None)
    pub avg_kmh: Option<f64>,
}

/// 車ごとの表の 1 行。
#[derive(Serialize)]
pub struct CarRow {
    pub car: Option<String>,
    pub car_class: Option<String>,
    pub count: usize,
    pub best: Option<f64>,
    pub best_id: i64,
    pub last: Option<f64>,
    pub potential: Option<f64>,
    pub room: Option<f64>,
}

/// ステージの情報(最後の走行のもの)。distance_km は 0 や無しなら None、あれば Python の書き方の文字。
#[derive(Serialize)]
pub struct StageInfo {
    pub stage_ja: Option<String>,
    pub rally: Option<String>,
    pub country: Option<String>,
    pub distance_km: Option<String>,
    pub surface: Option<String>,
}

#[derive(Serialize)]
pub struct Verdicts {
    pub trend: Option<Verdict>,
    pub sections: Option<Verdict>,
    pub consistency: Option<Verdict>,
    pub conditions: Option<Verdict>,
}

/// 選んだ車の分析。
#[derive(Serialize)]
pub struct Analysis {
    pub car: Option<String>,
    pub cars: Vec<Option<String>>,
    pub n: usize,
    pub n_complete: usize,
    pub pb_history: Option<PbHistory>,
    pub compare: Option<Compare>,
    pub heat: Option<Heat>,
    pub stats: Option<Stats>,
    pub hist: Option<Histogram>,
    #[serde(rename = "box")]
    pub box_: Option<SplitBox>,
    pub conditions: Vec<ConditionChart>,
    pub verdict: Verdicts,
}

/// ペースノートの 1 行(km は Python の "%.2f" で出す)。
#[derive(Serialize)]
pub struct Pacenote {
    pub km: f64,
    pub note: String,
}

#[derive(Serialize)]
pub struct StagePage {
    pub stage: String,
    pub info: StageInfo,
    /// 新しい順(画面の全走行の表と同じ並び)
    pub runs: Vec<StageRun>,
    pub cars: Vec<CarRow>,
    pub stage_total: f64,
    pub n_splits: usize,
    pub charts: Vec<(String, String, Option<ProgressChart>)>,
    pub a: Analysis,
    pub pacenotes: Vec<Pacenote>,
    pub course: Option<CourseChart>,
    /// ペースノートが DB に 1 件も無い(Tauri の殻で、区間の帯の上に取り込みの案内を出す)
    pub no_pacenotes: bool,
}

/// 平均時速(web::avg_speed)。
fn avg_speed(run: &StageRun) -> Option<f64> {
    web::avg_speed(run.distance_km, run.time_sec, run.penalty.as_deref())
}

/// 区間ベスト(区間ごとの最速)をつないだタイム(webapp.split_potential)。全区間に記録があるときだけ。
fn split_potential(con: &Connection, stage_id: i64, car_id: Option<i64>) -> Result<Option<f64>> {
    let mut stmt = con.prepare(
        "SELECT sp.n, MIN(sp.time_ms) AS best FROM splits sp JOIN runs r ON r.id = sp.run_id \
         WHERE r.stage_id = ?1 AND r.car_id IS ?2 AND r.stale = 0 AND r.retired = 0 GROUP BY sp.n ORDER BY sp.n",
    )?;
    let rows = stmt
        .query_map((stage_id, car_id), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let in_order = rows.iter().enumerate().all(|(i, (n, _))| *n == i as i64 + 1);
    if rows.is_empty() || !in_order {
        return Ok(None);
    }
    let total: i64 = rows.iter().map(|(_, best)| best).sum();
    Ok(Some(total as f64 / 1000.0))
}

/// ステージの区間の数(webapp の n_splits: 全走行の区間の最大番号。表示は MAX_SPLITS まで)。
fn max_split(con: &Connection, stage_id: i64) -> Result<usize> {
    let n: Option<i64> = con.query_row(
        "SELECT MAX(n) FROM splits sp JOIN runs r ON r.id = sp.run_id WHERE r.stage_id = ?1",
        [stage_id],
        |r| r.get(0),
    )?;
    Ok((n.unwrap_or(0).max(0) as usize).min(MAX_SPLITS))
}

/// ステージの全走行(古い順。stale を含む。Python 版の SELECT * FROM v_runs WHERE stage = ?)。
fn stage_runs(tr: Tr, con: &Connection, stage: &str) -> Result<Vec<StageRun>> {
    let splits: Vec<String> = (1..=MAX_SPLITS).map(|i| format!("split{i}")).collect();
    let mut stmt = con.prepare(&format!(
        "SELECT id, taken_at, time, time_sec, penalty, weather, car, car_class, car_id, stage_id, stage, distance_km, \
         retired, stale, stage_ja, rally, country, surface, {}, country_en FROM v_runs WHERE stage = ?1 ORDER BY taken_at",
        splits.join(", ")
    ))?;
    let rows = stmt.query_map([stage], |r| {
        Ok(StageRun {
            id: r.get(0)?,
            taken_at: r.get(1)?,
            time: r.get(2)?,
            time_sec: r.get(3)?,
            penalty: r.get(4)?,
            weather: r.get(5)?,
            car: r.get(6)?,
            car_class: r.get(7)?,
            car_id: r.get(8)?,
            stage_id: r.get(9)?,
            stage: r.get(10)?,
            distance_km: r.get(11)?,
            retired: r.get::<_, Option<i64>>(12)?.unwrap_or(0) != 0,
            stale: r.get::<_, Option<i64>>(13)?.unwrap_or(0) != 0,
            stage_ja: r.get(14)?,
            rally: r.get(15)?,
            country: web::country_name(tr, r.get(16)?, r.get("country_en")?),
            surface: r.get(17)?,
            best: None,
            delta: None,
            splits: (0..MAX_SPLITS).map(|i| r.get(18 + i)).collect::<rusqlite::Result<Vec<_>>>()?,
            avg_kmh: None,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// 推移グラフに入れる形に変える(value は車ごとの系列の値: タイムか平均時速)。
fn trend_runs(runs: &[StageRun], value: impl Fn(&StageRun) -> Option<f64>) -> Vec<TrendRun> {
    runs.iter()
        .map(|r| TrendRun {
            id: r.id,
            taken_at: r.taken_at.clone(),
            car: r.car.clone(),
            time: r.time.clone(),
            penalty: r.penalty.clone(),
            value: value(r),
        })
        .collect()
}

/// 画面を描く。ステージが無ければ None(404)。
pub fn page(ctx: &Ctx, req: &Request, stage: &str) -> Result<Option<String>> {
    let con = ctx.con;
    let tr = Tr(ctx.lang);
    let mut runs = stage_runs(tr, con, stage)?;
    let Some(info_row) = runs.last().cloned() else { return Ok(None) };
    let best: HashMap<web::StageCarKey, Option<f64>> = web::best_times(con)?.into_iter().collect();
    for r in runs.iter_mut() {
        r.best = best.get(&(stage.to_string(), r.car.clone())).copied().flatten();
        r.delta = match (r.time_sec, r.best) {
            (Some(t), Some(b)) => Some(t - b),
            _ => None,
        };
        r.avg_kmh = avg_speed(r);
    }

    // 車ごと(最初に出てきた順)
    let mut per_car: Vec<(Option<String>, Vec<&StageRun>)> = Vec::new();
    for r in &runs {
        match per_car.iter_mut().find(|(c, _)| *c == r.car) {
            Some((_, rs)) => rs.push(r),
            None => per_car.push((r.car.clone(), vec![r])),
        }
    }
    let mut cars: Vec<CarRow> = Vec::new();
    for (car, rs) in &per_car {
        let b = best.get(&(stage.to_string(), car.clone())).copied().flatten();
        let pot = split_potential(con, rs[0].stage_id, rs[0].car_id)?;
        // 自己ベストの走行(同じなら先に走った方。Python の min と同じ)
        let mut best_run = rs[0];
        for r in rs.iter().skip(1) {
            if r.time_sec.unwrap_or(1e9) < best_run.time_sec.unwrap_or(1e9) {
                best_run = r;
            }
        }
        let last = rs[rs.len() - 1];
        cars.push(CarRow {
            car: car.clone(),
            car_class: last.car_class.clone(),
            count: rs.len(),
            best: b,
            best_id: best_run.id,
            last: last.time_sec,
            potential: pot,
            room: match (pot, b) {
                (Some(p), Some(b)) => Some(b - p),
                _ => None,
            },
        });
    }
    // 速い順(自己ベストのない車は最後)。同じなら先に並んだ順
    cars.sort_by(|a, b| a.best.unwrap_or(1e9).total_cmp(&b.best.unwrap_or(1e9)));

    // 分析する車(区間・安定性・条件のタブは車ごと)。指定が無ければ走行の多い車
    let mut by_count: Vec<&CarRow> = cars.iter().collect();
    by_count.sort_by_key(|c| std::cmp::Reverse(c.count));
    let car_names: Vec<Option<String>> = by_count.iter().map(|c| c.car.clone()).collect();
    let want: Option<String> = req.query.iter().find(|(k, _)| k == "car").map(|(_, v)| v.clone());
    let sel: Option<String> = if car_names.contains(&want) { want } else { car_names[0].clone() };
    let sel_runs = &per_car.iter().find(|(c, _)| *c == sel).expect("選んだ車がある").1;
    let car_id = sel_runs[0].car_id;

    let a_runs = run_data::load_runs(con, info_row.stage_id, car_id)?;
    let run_url = web::run_url;
    let pacenotes: Vec<(f64, String)> = {
        let mut stmt = con.prepare("SELECT km, note FROM pacenotes WHERE stage_id = ?1 ORDER BY seq")?;
        let rows = stmt
            .query_map([info_row.stage_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };
    let sel_name = sel.clone().unwrap_or_else(|| "None".to_string());
    let compare = course_compare(tr, &a_runs, &run_url, &pacenotes, info_row.distance_km);
    let stats_v = stats(&a_runs);
    let box_v = split_box(tr, &a_runs);
    let conditions = condition_charts(tr, &a_runs, &run_url);
    let verdicts = Verdicts {
        trend: verdict_trend(tr, &a_runs, &sel_name),
        sections: compare.as_ref().and_then(|cp| verdict_sections(tr, cp, None)),
        consistency: verdict_consistency(tr, &a_runs, stats_v.as_ref(), box_v.as_ref(), compare.as_ref()),
        conditions: verdict_conditions(tr, &a_runs, &conditions),
    };
    let analysis = Analysis {
        car: sel.clone(),
        cars: car_names,
        n: a_runs.len(),
        n_complete: a_runs.iter().filter(|r| r.complete).count(),
        pb_history: pb_history(tr, &a_runs, &run_url),
        compare,
        heat: heatmap(tr, &a_runs, &run_url, 15),
        stats: stats_v,
        hist: histogram(tr, &a_runs),
        box_: box_v,
        conditions,
        verdict: verdicts,
    };

    let charts = vec![
        (
            tr.t("chart-time-title", &[]),
            tr.t("chart-time-sub", &[]),
            time_chart(&trend_runs(&runs, |r| r.time_sec)),
        ),
        (
            tr.t("chart-speed-title", &[]),
            tr.t("chart-speed-sub", &[]),
            speed_chart(&trend_runs(&runs, avg_speed)),
        ),
    ];
    let stage_total = py_sum(runs.iter().map(|r| r.time_sec.unwrap_or(0.0)));
    let course = (!pacenotes.is_empty()).then(|| course_chart(tr, &pacenotes, info_row.distance_km));
    let info = StageInfo {
        stage_ja: info_row.stage_ja.clone(),
        rally: info_row.rally.clone(),
        country: info_row.country.clone(),
        distance_km: info_row.distance_km.filter(|d| *d != 0.0).map(py_float),
        surface: info_row.surface.clone(),
    };
    let n_splits = max_split(con, info_row.stage_id)?;
    runs.reverse();
    let page = StagePage {
        stage: stage.to_string(),
        info,
        runs,
        cars,
        stage_total,
        n_splits,
        charts,
        a: analysis,
        pacenotes: pacenotes.into_iter().map(|(km, note)| Pacenote { km, note }).collect(),
        course,
        no_pacenotes: web::no_pacenotes(con)?,
    };
    Ok(Some(web::render(ctx, req, "stage.html", "stage_page", &page)?))
}
