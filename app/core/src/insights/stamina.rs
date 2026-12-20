//! 集中力の持続(休憩の目安。Python 版 insights.py の stamina・stamina_verdict)。
//! 続けて走ると、何走目・何分目からタイムが落ちるか。差は時間帯とタイム(tod)と同じく、同じステージ・車を
//! 別の日に走った前後の走行(並び順で近い 3 本)の中央値と比べる。上達の分と、ステージ・車による違いを除くため。

use chrono::{NaiveDate, NaiveDateTime};
use serde::Serialize;

use super::tod::{play_day, tod_svg, Band, TOD_CLEAR, TOD_CRASH, TOD_NEIGHBORS};
use super::Combo;
use crate::charts::stats::median;
use crate::charts::verdict::{item, verdict, Item, Verdict};
use crate::i18n::{int_arg, s as txt, Tr};
use crate::pyrandom::PyRandom;

/// 前の走行からこの分数より空いたら、休憩をはさんだ別の回として数える。
const STAMINA_GAP: i64 = 30;
/// 続けて何走目か(a 走目〜b 走目)。最後は「6 走目〜」。
const STAMINA_RUN_BINS: [(usize, usize); 6] = [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, usize::MAX)];
/// 回の最初の走行から何分目か(a 分〜b 分)。最後は「90 分〜」。
const STAMINA_MIN_BINS: [(i64, i64); 4] = [(0, 30), (30, 60), (60, 90), (90, i64::MAX)];
/// 区切りごとに、これ未満の走行数では言い切らない。
pub const MIN_STAMINA_RUNS: usize = 15;
/// 幅の標本数(弱点の傾向と同じ 300)。
const BOOT: usize = super::BOOT;

#[derive(Serialize)]
pub struct Stamina {
    pub run_svg: String,
    pub min_svg: String,
    pub verdict: Verdict,
}

/// 日時(taken_at)。読めなければ None。
fn parse_time(taken_at: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(taken_at, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(taken_at, "%Y-%m-%d %H:%M"))
        .ok()
}

/// 区切り 1 つぶんの結果(Python の _stamina_row)。走行があるときだけ rng を使う。
fn stamina_row(name: String, v: &[f64], rng: &mut PyRandom) -> Band {
    let n = v.len();
    let enough = n >= MIN_STAMINA_RUNS;
    let mut row = Band { name, hours: String::new(), n, enough, med: 0.0, lo: 0.0, hi: 0.0, crash: 0.0, tag: "" };
    if !v.is_empty() {
        let mut boot: Vec<f64> = (0..BOOT).map(|_| median(&rng.choices(v, n))).collect();
        boot.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
        row.med = median(v);
        row.lo = boot[(BOOT as f64 * 0.1) as usize];
        row.hi = boot[(BOOT as f64 * 0.9) as usize];
        row.crash = v.iter().filter(|x| **x >= TOD_CRASH).count() as f64 / n as f64;
        row.tag = if !enough {
            ""
        } else if row.lo > 0.0 && row.med >= TOD_CLEAR {
            "slow"
        } else if row.hi < 0.0 && row.med <= -TOD_CLEAR {
            "fast"
        } else {
            ""
        };
    }
    row
}

/// タイムが落ちる最初の区切り(最初の区切りは、走り始めなので除く)と、その理由("slow" / "crash")。
fn stamina_drop(rows: &[Band], crash_all: f64) -> Option<(usize, &'static str)> {
    for (i, r) in rows.iter().enumerate().skip(1) {
        if !r.enough {
            continue;
        }
        if r.tag == "slow" {
            return Some((i, "slow"));
        }
        if r.crash >= (crash_all * 1.5).max(crash_all + 0.05) {
            return Some((i, "crash"));
        }
    }
    None
}

/// 時刻の順に並んだ走行の、続けて走った回の中での (何走目, 回の最初の走行から何分目)。
/// 前の走行から STAMINA_GAP 分より空いたら、新しい回にする。
fn session_positions(times: &[NaiveDateTime]) -> Vec<(usize, f64)> {
    let mut out = Vec::with_capacity(times.len());
    let (mut start, mut k) = (None, 0usize);
    for (i, t) in times.iter().enumerate() {
        if i == 0 || (*t - times[i - 1]).num_seconds() > STAMINA_GAP * 60 {
            start = Some(*t);
            k = 0;
        }
        k += 1;
        let s = start.unwrap_or(*t);
        out.push((k, (*t - s).num_seconds() as f64 / 60.0));
    }
    out
}

/// 続けて走ると、何走目・何分目からタイムが落ちるか(Python の stamina)。差を出せた走行が 30 本に満たなければ None。
/// 続けて走った回は、日時の分かる全部の走行を時刻の順に並べ、前の走行から STAMINA_GAP 分より空いたら区切る
/// (差を出せない走行も、何走目かには数える)。
pub fn stamina(tr: Tr, combos: &[Combo]) -> Option<Stamina> {
    let mut pts: Vec<(NaiveDateTime, Option<f64>)> = Vec::new();
    for c in combos {
        let rs: Vec<(f64, NaiveDateTime, NaiveDate)> = c
            .runs
            .iter()
            .filter(|r| !r.taken_at.is_empty() && !r.taken_at.starts_with("0000"))
            .filter_map(|r| Some((r.time, parse_time(&r.taken_at)?, play_day(&r.taken_at)?)))
            .collect();
        for (i, (time, at, day)) in rs.iter().enumerate() {
            let mut others: Vec<(usize, f64)> =
                rs.iter().enumerate().filter(|(_, (_, _, d))| d != day).map(|(j, (t, _, _))| (i.abs_diff(j), *t)).collect();
            let dev = if others.len() >= 2 {
                others.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)));
                let near: Vec<f64> = others.iter().take(TOD_NEIGHBORS).map(|o| o.1).collect();
                Some(time / median(&near) - 1.0)
            } else {
                None
            };
            pts.push((*at, dev));
        }
    }
    // 同じ時刻は、組の順のまま(Python の sort と同じく安定)
    pts.sort_by_key(|p| p.0);
    let mut by_run: Vec<Vec<f64>> = vec![Vec::new(); STAMINA_RUN_BINS.len()];
    let mut by_min: Vec<Vec<f64>> = vec![Vec::new(); STAMINA_MIN_BINS.len()];
    let times: Vec<NaiveDateTime> = pts.iter().map(|p| p.0).collect();
    for ((k, mins), (_, dev)) in session_positions(&times).into_iter().zip(&pts) {
        let Some(dev) = dev else { continue };
        if let Some(i) = STAMINA_RUN_BINS.iter().position(|(a, b)| *a <= k && k <= *b) {
            by_run[i].push(*dev);
        }
        if let Some(i) = STAMINA_MIN_BINS.iter().position(|(a, b)| *a as f64 <= mins && mins < *b as f64) {
            by_min[i].push(*dev);
        }
    }
    let total: usize = by_run.iter().map(Vec::len).sum();
    if total < MIN_STAMINA_RUNS * 2 {
        return None;
    }
    let mut rng = PyRandom::new(2);
    let run_rows: Vec<Band> = STAMINA_RUN_BINS
        .iter()
        .zip(&by_run)
        .map(|((a, b), v)| {
            let key = if a == b { "stamina-run" } else { "stamina-run-more" };
            stamina_row(tr.t(key, &[("n", int_arg(*a as i64))]), v, &mut rng)
        })
        .collect();
    let min_rows: Vec<Band> = STAMINA_MIN_BINS
        .iter()
        .zip(&by_min)
        .map(|((a, b), v)| {
            let name = if *b < i64::MAX {
                tr.t("stamina-min", &[("a", int_arg(*a)), ("b", int_arg(*b))])
            } else {
                tr.t("stamina-min-more", &[("a", int_arg(*a))])
            };
            stamina_row(name, v, &mut rng)
        })
        .collect();
    let all_dev: Vec<f64> = by_run.iter().flatten().copied().collect();
    let crash_all = all_dev.iter().filter(|x| **x >= TOD_CRASH).count() as f64 / all_dev.len() as f64;
    Some(Stamina {
        run_svg: tod_svg(tr, &run_rows, &tr.t("stamina-run-label", &[])),
        min_svg: tod_svg(tr, &min_rows, &tr.t("stamina-min-label", &[])),
        verdict: stamina_verdict(tr, &run_rows, &min_rows, crash_all, total),
    })
}

/// 一言(Python の stamina_verdict)。
fn stamina_verdict(tr: Tr, run_rows: &[Band], min_rows: &[Band], crash_all: f64, n: usize) -> Verdict {
    let detail = |r: &Band| {
        tr.t(
            "stamina-detail",
            &[
                ("name", txt(&r.name)),
                ("med", txt(format!("{:+.1}", r.med * 100.0))),
                ("lo", txt(format!("{:+.1}", r.lo * 100.0))),
                ("hi", txt(format!("{:+.1}", r.hi * 100.0))),
                ("n", int_arg(r.n as i64)),
                ("crash", txt(format!("{:.0}", r.crash * 100.0))),
            ],
        )
    };
    let why = |reason: &str| tr.t(if reason == "slow" { "stamina-why-slow" } else { "stamina-why-crash" }, &[]);
    let (rd, md) = (stamina_drop(run_rows, crash_all), stamina_drop(min_rows, crash_all));
    let mut items: Vec<Option<Item>> = Vec::new();
    let head;
    if rd.is_some() || md.is_some() {
        let runs = rd.map(|(i, _)| STAMINA_RUN_BINS[i].0 as i64 - 1);
        let mins = md.map(|(i, _)| STAMINA_MIN_BINS[i].0);
        head = match (runs, mins) {
            (Some(r), Some(m)) => tr.t("stamina-head-both", &[("runs", int_arg(r)), ("mins", int_arg(m))]),
            (Some(r), None) => tr.t("stamina-head-runs", &[("runs", int_arg(r))]),
            (None, Some(m)) => tr.t("stamina-head-mins", &[("mins", int_arg(m))]),
            (None, None) => unreachable!("どちらかはある"),
        };
        if let (Some((i, reason)), Some(r)) = (rd, runs) {
            let row = &run_rows[i];
            let text = tr.t("stamina-item-runs", &[("name", txt(&row.name)), ("why", txt(why(reason))), ("runs", int_arg(r))]);
            items.push(Some(item(text, detail(row))));
        }
        if let (Some((i, reason)), Some(m)) = (md, mins) {
            let row = &min_rows[i];
            let text = tr.t("stamina-item-mins", &[("name", txt(&row.name)), ("why", txt(why(reason))), ("mins", int_arg(m))]);
            items.push(Some(item(text, detail(row))));
        }
    } else {
        head = tr.t("stamina-head-none", &[]);
        let ok_r = run_rows.iter().rev().find(|r| r.enough);
        let ok_m = min_rows.iter().rev().find(|r| r.enough);
        if let (Some(r), Some(m)) = (ok_r, ok_m) {
            let text = tr.t("stamina-item-fine", &[("runs", txt(&r.name)), ("mins", txt(&m.name))]);
            items.push(Some(item(text, detail(r))));
        }
        if let Some(r) = run_rows.iter().find(|r| r.n > 0 && r.n < MIN_STAMINA_RUNS) {
            let text = tr.t(
                "stamina-item-more",
                &[("name", txt(&r.name)), ("n", int_arg(r.n as i64)), ("left", int_arg((MIN_STAMINA_RUNS - r.n) as i64))],
            );
            items.push(Some(item(text, detail(r))));
        }
    }
    let note = tr.t("stamina-note", &[("n", int_arg(n as i64)), ("gap", int_arg(STAMINA_GAP)), ("min", int_arg(MIN_STAMINA_RUNS as i64))]);
    verdict(head, items, Some(note))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(n: usize, med: f64, lo: f64, crash: f64, tag: &'static str) -> Band {
        Band { name: String::new(), hours: String::new(), n, enough: n >= MIN_STAMINA_RUNS, med, lo, hi: med, crash, tag }
    }

    /// 20 日間、毎日 6 つのステージを 10 分おきに続けて走る(並びは日ごとに 1 つずつずらす)。4 走目からは 4% 遅い。
    fn tired_after_three() -> Vec<Combo> {
        use crate::charts::runs::Run;
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().and_hms_opt(20, 0, 0).unwrap();
        (0..6)
            .map(|x: i64| {
                let runs = (0..20)
                    .map(|d: i64| {
                        let pos = (x + d) % 6;
                        let at = start + chrono::Duration::days(d) + chrono::Duration::minutes(10 * pos);
                        Run {
                            id: x * 100 + d,
                            n: d + 1,
                            taken_at: at.format("%Y-%m-%d %H:%M:%S").to_string(),
                            time: if pos >= 3 { 104.0 } else { 100.0 },
                            penalty: 0.0,
                            weather: None,
                            mode: None,
                            tcs: None,
                            abs: None,
                            splits: Default::default(),
                            complete: false,
                        }
                    })
                    .collect();
                Combo {
                    stage: format!("S{x}"),
                    stage_ja: None,
                    car: "Car".into(),
                    stage_id: x,
                    car_id: Some(1),
                    length_km: None,
                    surface: "gravel",
                    runs,
                    notes: Vec::new(),
                }
            })
            .collect()
    }

    #[test]
    fn a_drop_after_three_runs_and_thirty_minutes_is_the_break_hint() {
        let st = stamina(Tr(crate::settings::Lang::Ja), &tired_after_three()).expect("走行が足りる");
        assert_eq!(st.verdict.head, "3 走か 30 分を目安に休憩を");
        assert!(st.verdict.items[0].text.starts_with("4 走目からタイムが遅くなる"), "{}", st.verdict.items[0].text);
        assert!(st.verdict.items[1].text.starts_with("走り始めて30〜60 分はタイムが遅くなる"), "{}", st.verdict.items[1].text);
    }

    #[test]
    fn a_gap_of_more_than_thirty_minutes_starts_a_new_session() {
        let t0 = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().and_hms_opt(20, 0, 0).unwrap();
        let at = |m: i64| t0 + chrono::Duration::minutes(m);
        // 0・12・42 分(30 分ちょうどは同じ回)・73 分(31 分空いた → 新しい回)・80 分
        let got = session_positions(&[at(0), at(12), at(42), at(73), at(80)]);
        assert_eq!(got, vec![(1, 0.0), (2, 12.0), (3, 42.0), (1, 0.0), (2, 7.0)]);
    }

    #[test]
    fn the_first_bin_is_never_the_drop_and_too_few_runs_are_skipped() {
        let rows = [band(40, 0.02, 0.01, 0.2, "slow"), band(30, 0.0, -0.01, 0.15, ""), band(5, 0.05, 0.03, 0.6, "")];
        assert_eq!(stamina_drop(&rows, 0.15), None, "走り始めと、15 走に足りない区切りは見ない");
        let rows = [band(40, 0.0, -0.01, 0.15, ""), band(30, 0.0, -0.01, 0.15, ""), band(20, 0.015, 0.004, 0.15, "slow")];
        assert_eq!(stamina_drop(&rows, 0.15), Some((2, "slow")));
        let rows = [band(40, 0.0, -0.01, 0.15, ""), band(20, 0.0, -0.01, 0.30, "")];
        assert_eq!(stamina_drop(&rows, 0.15), Some((1, "crash")), "崩れた走行が全体の 1.5 倍");
    }
}
