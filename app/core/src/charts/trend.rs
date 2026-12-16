//! 推移のグラフ(Python 版 webapp.py の progress_chart・time_chart・speed_chart と charts.pb_history)。
//! 座標は Python が str(float) で書く値(round(x, 1) の結果)を文字で持つ。テンプレートはその文字をそのまま出す。

use serde::Serialize;

use super::fmt::{fmt_g, fmt_t, py_float, round_to, when};
use super::runs::Run;
use super::stats::{first_max_by, first_min_by, ticks};
use super::svg::{path, point, Margin, Svg};
use crate::i18n::{int_arg, s as txt, Tr};
use crate::web::filters::laptime;

/// 車ごとの系列の色の数(CSS の --series-1〜8)。
const SERIES: usize = 8;

/// 推移グラフに入る 1 走(webapp の v_runs の行から)。value が None の走行は点を打たない。
pub struct TrendRun {
    pub id: i64,
    pub taken_at: String,
    pub car: Option<String>,
    pub time: String,
    pub penalty: Option<String>,
    pub value: Option<f64>,
}

#[derive(Serialize)]
pub struct TrendPoint {
    pub x: String,
    pub y: String,
    /// 「ベスト」の文字の y(Python の p.y ± 14/24 の結果)
    pub text_y: String,
    pub id: i64,
    pub value: String,
    pub taken_at: String,
    pub n: usize,
    pub car: Option<String>,
    pub penalty: String,
    pub best: bool,
}

#[derive(Serialize)]
pub struct TrendSeries {
    pub car: Option<String>,
    pub slot: usize,
    pub points: Vec<TrendPoint>,
    pub path: String,
}

#[derive(Serialize)]
pub struct TrendTick {
    pub y: String,
    pub text_y: String,
    pub label: String,
}

#[derive(Serialize)]
pub struct TrendXTick {
    pub x: String,
    pub label: usize,
}

#[derive(Serialize)]
pub struct ProgressChart {
    pub w: i64,
    pub h: i64,
    pub left: i64,
    pub right: i64,
    pub top: i64,
    pub bottom: i64,
    pub ticks: Vec<TrendTick>,
    pub xticks: Vec<TrendXTick>,
    pub series: Vec<TrendSeries>,
}

/// 目盛りの間隔(_tick_step): 4〜6 本になる候補の最初のもの。
fn tick_step(span: f64, steps: &[f64]) -> f64 {
    steps.iter().copied().find(|s| span / s <= 6.0).unwrap_or(*steps.last().expect("候補がある"))
}

/// 1 ステージ内の推移グラフ。x = そのステージでの走行回数、y = value。車ごとに 1 系列(色は登場順で固定)。
/// y 軸は値が大きいほど上(タイムなら下ほど速い、時速なら上ほど速い)。
pub fn progress_chart(
    runs: &[TrendRun],
    steps: &[f64],
    tick_label: &dyn Fn(f64) -> String,
    label: &dyn Fn(&TrendRun, f64) -> String,
    higher_is_better: bool,
) -> Option<ProgressChart> {
    const W: f64 = 720.0;
    const H: f64 = 260.0;
    const L: f64 = 64.0;
    const R: f64 = 16.0;
    const T: f64 = 16.0;
    const B: f64 = 36.0;
    let pts: Vec<(usize, &TrendRun, f64)> = runs.iter().enumerate().filter_map(|(i, r)| r.value.map(|v| (i, r, v))).collect();
    if pts.len() < 2 {
        return None;
    }
    let ys: Vec<f64> = pts.iter().map(|p| p.2).collect();
    let lo0 = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let hi0 = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let pad = ((hi0 - lo0) * 0.15).max(steps[0]);
    let (lo, hi) = (lo0 - pad, hi0 + pad);
    let n = runs.len();
    let x = |i: usize| L + (W - L - R) * (if n > 1 { i as f64 / (n - 1) as f64 } else { 0.5 });
    let y = |v: f64| T + (H - T - B) * (hi - v) / (hi - lo);

    let step = tick_step(hi - lo, steps);
    let mut tick_list = Vec::new();
    let mut v = ((lo / step) as i64 + 1) as f64 * step;
    while v < hi {
        let yr = round_to(y(v), 1);
        tick_list.push(TrendTick { y: py_float(yr), text_y: py_float(yr + 4.0), label: tick_label(v) });
        v += step;
    }

    // 車の登場順(タイムと時速のグラフで同じ色になるように、全走行で数える)
    let mut cars: Vec<Option<String>> = Vec::new();
    for r in runs {
        if !cars.contains(&r.car) {
            cars.push(r.car.clone());
        }
    }
    let mut series = Vec::new();
    for (ci, car) in cars.iter().enumerate() {
        let sp: Vec<(usize, &TrendRun, f64)> = pts.iter().copied().filter(|p| p.1.car == *car).collect();
        if sp.is_empty() {
            continue;
        }
        // 車ごとのベストの点に印を付ける(先に出た方が勝つ、Python の min / max と同じ)
        let best = if higher_is_better {
            first_max_by(&sp, |p| p.2).map(|p| p.0)
        } else {
            first_min_by(&sp, |p| p.2).map(|p| p.0)
        };
        let mut points = Vec::new();
        for &(i, r, v) in &sp {
            let (xr, yr) = (round_to(x(i), 1), round_to(y(v), 1));
            points.push(TrendPoint {
                x: py_float(xr),
                y: py_float(yr),
                text_y: py_float(if yr > 40.0 { yr - 14.0 } else { yr + 24.0 }),
                id: r.id,
                value: label(r, v),
                taken_at: r.taken_at.clone(),
                n: i + 1,
                car: r.car.clone(),
                penalty: r.penalty.clone().unwrap_or_default(),
                best: Some(i) == best,
            });
        }
        let path_d = points
            .iter()
            .enumerate()
            .map(|(j, p)| format!("{}{},{}", if j == 0 { "M" } else { "L" }, p.x, p.y))
            .collect::<Vec<_>>()
            .join(" ");
        series.push(TrendSeries { car: car.clone(), slot: ci % SERIES + 1, points, path: path_d });
    }
    let every = if n <= 20 { 1 } else { (n / 10).max(1) };
    let xticks = (0..n)
        .step_by(every)
        .map(|i| TrendXTick { x: py_float(round_to(x(i), 1)), label: i + 1 })
        .collect();
    Some(ProgressChart {
        w: W as i64,
        h: H as i64,
        left: L as i64,
        right: (W - R) as i64,
        top: T as i64,
        bottom: (H - B) as i64,
        ticks: tick_list,
        xticks,
        series,
    })
}

/// タイムの推移(縦軸は秒。目盛りは分:秒)。
pub fn time_chart(runs: &[TrendRun]) -> Option<ProgressChart> {
    let tick = |v: f64| {
        let lab = laptime(Some(v));
        if lab.ends_with(".000") {
            lab[..lab.len() - 4].to_string()
        } else {
            lab[..lab.len() - 2].to_string()
        }
    };
    progress_chart(runs, &[0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0], &tick, &|r, _| r.time.clone(), false)
}

/// 平均時速の推移(縦軸は km/h。上ほど速い)。
pub fn speed_chart(runs: &[TrendRun]) -> Option<ProgressChart> {
    progress_chart(
        runs,
        &[0.5, 1.0, 2.0, 5.0, 10.0, 20.0],
        &|v| fmt_g(v, false),
        &|r, v| format!("{v:.1} km/h({})", r.time),
        true,
    )
}

/// 自己ベスト(その時点までの最速)の階段グラフ。更新した走行に点を打つ。
#[derive(Serialize)]
pub struct PbHistory {
    pub svg: String,
    pub updates: i64,
}

pub fn pb_history(tr: Tr, runs: &[Run], run_url: &dyn Fn(i64) -> String) -> Option<PbHistory> {
    if runs.len() < 2 {
        return None;
    }
    let mut svg = Svg::new(240.0, &tr.t("trend-pb-label", &[]), Margin::DEFAULT);
    let n = runs.len();
    let mut best: Option<f64> = None;
    let mut steps = Vec::with_capacity(n);
    let mut updates: Vec<(&Run, Option<f64>)> = Vec::new();
    for r in runs {
        let better = match best {
            None => true,
            Some(b) => r.time < b - 0.0005,
        };
        if better {
            let gain = best.map(|b| b - r.time);
            best = Some(r.time);
            updates.push((r, gain));
        }
        steps.push(best.expect("更新の後は値がある"));
    }
    let lo0 = steps.iter().copied().fold(f64::INFINITY, f64::min);
    let hi0 = steps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let pad = ((hi0 - lo0) * 0.12).max(0.5);
    let (lo, hi) = (lo0 - pad, hi0 + pad);
    let (sl, sr, st, sb) = (svg.l, svg.r, svg.t, svg.b);
    let x = |i: usize| sl + (sr - sl) * (i as f64 / (n - 1) as f64);
    let y = |v: f64| st + (sb - st) * (hi - v) / (hi - lo);
    for t in ticks(lo, hi, 5.0) {
        let full = fmt_t(t, false);
        let label = if full.ends_with(".000") { fmt_t(t, true) } else { full[..full.len() - 2].to_string() };
        svg.hgrid(y(t), &label);
    }
    svg.baseline(None);
    for i in (0..n).step_by((n / 10).max(1)) {
        svg.vtick(x(i), &(i + 1).to_string(), None);
    }
    let line: Vec<(f64, f64)> = steps.iter().enumerate().map(|(i, v)| (x(i), y(*v))).collect();
    svg.add(path(&line, 1, false, true, false));
    for (r, gain) in &updates {
        let extra = match gain {
            Some(g) if *g != 0.0 => format!("\n{}", tr.t("trend-pb-gain", &[("g", txt(format!("{g:.3}")))])),
            _ => format!("\n{}", tr.t("trend-first-record", &[])),
        };
        let tip = tr.t(
            "trend-pb-tip",
            &[("time", txt(fmt_t(r.time, false))), ("n", int_arg(r.n)), ("when", txt(when(tr, &r.taken_at))), ("extra", txt(extra))],
        );
        let href = run_url(r.id);
        svg.add(point(x(r.n as usize - 1), y(r.time), 1, &tip, Some(&href), 5.0, false));
    }
    Some(PbHistory { svg: svg.render(), updates: updates.len() as i64 - 1 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_labels_and_series_slots() {
        let runs: Vec<TrendRun> = (0..3)
            .map(|i| TrendRun {
                id: i,
                taken_at: "2026-12-12 20:00:00".into(),
                car: Some(if i == 1 { "B".into() } else { "A".into() }),
                time: "05:25.566".into(),
                penalty: None,
                value: Some(325.0 + i as f64),
            })
            .collect();
        let chart = time_chart(&runs).expect("2 点以上");
        assert_eq!(chart.series.len(), 2);
        assert_eq!(chart.series[1].slot, 2);
        assert!(chart.series[0].points[0].best);
        assert_eq!(chart.xticks.len(), 3);
    }
}
