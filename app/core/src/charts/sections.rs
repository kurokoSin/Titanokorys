//! 区間の分析(Python 版 charts.py の「区間」: コース上で見比べる・ヒートマップ・区間の性格)。
//! 区間の分析には complete の走行だけを使う。区間の区切り(km)は区間タイムの中央値の比からの推定。

use std::collections::BTreeMap;

use serde::Serialize;

use super::course::{corners, draw_strip, fast_zones, hazard_count_list, hazard_counts, hazard_name, hazard_todo, hazards, course_km, Corner, Hazard, HAIRPIN, LANE};
use super::fmt::{esc, fmt_d, fmt_g, fmt_t, head, pct, when};
use super::runs::Run;
use super::stats::{first_min_by, median, py_sum, quantile, ticks};
use super::svg::{end_labels, path, point, tip_attr, Margin, Svg, SEQ, SEQ_DARK_TEXT};
use crate::i18n::{int_arg, s as txt, Tr};

/// 色の段階の候補(秒)。
const NICE: [f64; 15] = [0.2, 0.3, 0.5, 1.0, 1.5, 2.0, 3.0, 5.0, 8.0, 10.0, 15.0, 20.0, 30.0, 45.0, 60.0];
/// 区間の性格の「多い」の基準(コース平均の密度の何倍か)。
pub const HAZARD_RATIO: f64 = 1.5;

fn nice_up(v: f64) -> f64 {
    NICE.iter().copied().find(|n| *n >= v).unwrap_or(NICE[NICE.len() - 1])
}

/// 色の区切り(秒)。そのステージのロスの分布(20/40/60/80% 点)に合わせる。
/// 固定の秒数だと、大きく遅れるコースでは大半が一番濃い色になり、違いが見えなくなるため。
pub fn heat_thresholds(losses: &[f64]) -> Vec<f64> {
    let pos: Vec<f64> = losses.iter().copied().filter(|l| *l > 0.0005).collect();
    if pos.is_empty() {
        return vec![0.5, 1.0, 2.0, 5.0];
    }
    let mut out: Vec<f64> = Vec::new();
    for q in [0.2, 0.4, 0.6, 0.8] {
        let t = nice_up(quantile(&pos, q));
        if out.last().is_none_or(|last| t > *last) {
            out.push(t);
        }
    }
    while out.len() < 4 {
        let last = *out.last().expect("1 つは入っている");
        out.push(NICE.iter().copied().find(|n| *n > last).unwrap_or(last * 2.0));
    }
    out
}

/// 0 = 区間ベスト、1〜5 = ロスの小 → 大。
pub fn heat_bin(loss: f64, th: &[f64]) -> usize {
    if loss < 0.0005 {
        return 0;
    }
    th.iter().position(|t| loss < *t).map_or(th.len() + 1, |i| i + 1)
}

/// 凡例(色と、その色のロスの範囲)。
pub fn heat_legend(tr: Tr, th: &[f64]) -> Vec<(String, String)> {
    let g = |v: f64| txt(fmt_g(v, false));
    let range = |a: f64, b: f64| tr.t("heat-range", &[("a", g(a)), ("b", g(b))]);
    let labels = [
        tr.t("heat-best", &[]),
        tr.t("heat-upto", &[("v", g(th[0]))]),
        range(th[0], th[1]),
        range(th[1], th[2]),
        range(th[2], th[3]),
        tr.t("heat-over", &[("v", g(th[3]))]),
    ];
    SEQ.iter().zip(labels).map(|(c, l)| (c.to_string(), l)).collect()
}

/// ヒートマップの 1 マス。
#[derive(Serialize, Clone)]
pub struct Cell {
    pub txt: String,
    pub bg: String,
    pub dark: bool,
    pub tip: String,
    pub href: Option<String>,
}

fn cell(loss: f64, th: &[f64], tip: String, href: Option<String>) -> Cell {
    let b = heat_bin(loss, th);
    Cell {
        txt: if b == 0 { "★".to_string() } else { format!("{loss:.1}") },
        bg: SEQ[b].to_string(),
        dark: b >= SEQ_DARK_TEXT,
        tip,
        href,
    }
}

#[derive(Serialize)]
pub struct HeatRow {
    pub n: i64,
    pub date: String,
    pub time: String,
    pub pb: bool,
    pub href: String,
    pub cells: Vec<Cell>,
}

/// 走行(行)× 区間(列)の表。HTML の表で出す(行の名前が見切れないように)。
#[derive(Serialize)]
pub struct Heat {
    pub cols: Vec<i64>,
    pub rows: Vec<HeatRow>,
    pub medians: Vec<Cell>,
    pub best: Vec<String>,
    pub legend: Vec<(String, String)>,
    pub shown: usize,
    pub total: usize,
}

/// 区間ごとの区間ベスト(complete の走行の中での最速)。
fn best_splits(comp: &[&Run], ns: &[i64]) -> BTreeMap<i64, f64> {
    ns.iter()
        .map(|k| (*k, comp.iter().map(|r| r.splits[k]).fold(f64::INFINITY, f64::min)))
        .collect()
}

/// 直近 last 回の走行 × 区間の表。区間ベストからのロスを青の濃さで。いちばん下に区間ごとの中央値。
pub fn heatmap(tr: Tr, runs: &[Run], run_url: &dyn Fn(i64) -> String, last: usize) -> Option<Heat> {
    let comp: Vec<&Run> = runs.iter().filter(|r| r.complete).collect();
    if comp.len() < 2 {
        return None;
    }
    let ns: Vec<i64> = comp[0].splits.keys().copied().collect();
    let best = best_splits(&comp, &ns);
    let all_losses: Vec<f64> = comp.iter().flat_map(|r| ns.iter().map(|k| r.splits[k] - best[k])).collect();
    let th = heat_thresholds(&all_losses);
    let pb = first_min_by(&comp, |r| r.time).expect("2 回以上ある");

    let shown_runs = &comp[comp.len().saturating_sub(last)..];
    let mut rows = Vec::new();
    for r in shown_runs.iter().rev() {
        let cells = ns
            .iter()
            .map(|k| {
                let loss = r.splits[k] - best[k];
                let tip = tr.t(
                    "heat-tip",
                    &[
                        ("n", int_arg(r.n)),
                        ("k", int_arg(*k)),
                        ("time", txt(fmt_t(r.splits[k], false))),
                        ("best", txt(fmt_t(best[k], false))),
                        ("loss", txt(format!("{loss:.3}"))),
                    ],
                );
                cell(loss, &th, tip, Some(run_url(r.id)))
            })
            .collect();
        rows.push(HeatRow {
            n: r.n,
            date: head(&when(tr, &r.taken_at), 10),
            time: fmt_t(r.time, false),
            pb: r.id == pb.id,
            href: run_url(r.id),
            cells,
        });
    }
    let medians = ns
        .iter()
        .map(|k| {
            let m = median(&comp.iter().map(|r| r.splits[k] - best[k]).collect::<Vec<_>>());
            cell(m, &th, tr.t("sec-tip-median", &[("k", int_arg(*k)), ("n", int_arg(comp.len() as i64)), ("loss", txt(format!("{m:.3}")))]), None)
        })
        .collect();
    Some(Heat {
        cols: ns.clone(),
        rows,
        medians,
        best: ns.iter().map(|k| fmt_t(best[k], false)).collect(),
        legend: heat_legend(tr, &th),
        shown: shown_runs.len(),
        total: comp.len(),
    })
}

/// 区間分析の図(コース上で見比べる)と、その判断に使う値。
#[derive(Serialize)]
pub struct Compare {
    pub svg: String,
    pub with_notes: bool,
    pub latest: LatestView,
    pub n_lines: usize,
    pub ideal: f64,
    pub top: Vec<TopGain>,
    pub total: f64,
    pub heat_legend: Vec<(String, String)>,
    pub n_rows: usize,
    pub n_runs: usize,
    #[serde(skip)]
    pub ns: Vec<i64>,
    #[serde(skip)]
    pub gain: BTreeMap<i64, f64>,
    #[serde(skip)]
    pub ref_run: Run,
    #[serde(skip)]
    pub latest_run: Run,
    #[serde(skip)]
    pub bounds: Option<Vec<f64>>,
    #[serde(skip)]
    pub corners: Vec<Corner>,
    #[serde(skip)]
    pub hazards: Vec<Hazard>,
    #[serde(skip)]
    pub total_km: f64,
}

#[derive(Serialize)]
pub struct LatestView {
    pub n: i64,
}

#[derive(Serialize)]
pub struct TopGain {
    pub n: i64,
    pub gain: f64,
}

/// 目盛りの文字の並べ方(区間の線の位置)を決める。ペースノートがあれば距離の比、無ければ同じ幅。
fn bounds_by_notes(ns: &[i64], med: &BTreeMap<i64, f64>, total_km: f64) -> Vec<f64> {
    let tot: f64 = py_sum(med.values().copied());
    let tot = if tot == 0.0 { 1.0 } else { tot };
    let mut out = vec![0.0];
    let mut acc = 0.0;
    for k in ns {
        acc += med[k];
        out.push(total_km * acc / tot);
    }
    let last = out.len() - 1;
    out[last] = total_km;
    out
}

/// 区間の分析を、同じ横軸(距離)にそろえて縦に積んだ 1 枚の図。
/// 1. どこで差がついたか: 自己ベストの走行との累積の差(直近 5 回と、区間ベストをつないだ理想)
/// 2. どこを詰めると縮むか: 区間ごとの伸びしろ(中央値 − 区間ベスト)
/// 3. 走行ごとの区間ロス: 直近 8 回と中央値(色の濃さ)
/// 4. コーナーの帯(ペースノートがあるとき、1 本だけ)
pub fn course_compare(tr: Tr, runs: &[Run], run_url: &dyn Fn(i64) -> String, notes: &[(f64, String)], length_km: Option<f64>) -> Option<Compare> {
    const LAST_LINES: usize = 5;
    const LAST_ROWS: usize = 8;
    let comp: Vec<&Run> = runs.iter().filter(|r| r.complete).collect();
    if comp.len() < 2 {
        return None;
    }
    let ns: Vec<i64> = comp[0].splits.keys().copied().collect();
    let ref_run: Run = (**first_min_by(&comp, |r| r.time).expect("2 回以上ある")).clone();
    let best = best_splits(&comp, &ns);
    let med: BTreeMap<i64, f64> = ns
        .iter()
        .map(|k| (*k, median(&comp.iter().map(|r| r.splits[k]).collect::<Vec<_>>())))
        .collect();
    let gain: BTreeMap<i64, f64> = ns.iter().map(|k| (*k, med[k] - best[k])).collect();
    let mut order = ns.clone();
    order.sort_by(|a, b| gain[b].total_cmp(&gain[a]));
    let top: Vec<i64> = order.iter().copied().take((ns.len() / 4).max(1)).collect();

    let cs = corners(notes);
    let hz = hazards(notes);
    let with_notes = !cs.is_empty();
    let total_km = if with_notes { course_km(notes, length_km) } else { 1.0 };

    // 縦の配置(viewBox の座標)。1 画面(高さ 600px 程度)に 4 段が収まる大きさ。
    let (title_h, gap) = (15.0, 10.0);
    let (delta_h, gain_h, row_h, strip_h) = (112.0, 62.0, 11.0, 58.0 + LANE);
    let shown: Vec<&Run> = comp.iter().copied().filter(|r| r.id != ref_run.id).collect();
    let shown = &shown[shown.len().saturating_sub(LAST_LINES)..];
    let latest = shown[shown.len() - 1];
    let rows: Vec<&Run> = comp[comp.len().saturating_sub(LAST_ROWS)..].iter().rev().copied().collect();
    let heat_h = row_h * (rows.len() + 1) as f64 + 4.0;
    let y = 30.0;
    let d0 = y + title_h;
    let d1 = d0 + delta_h;
    let g0 = d1 + gap + title_h;
    let g1 = g0 + gain_h;
    let h0 = g1 + gap + title_h;
    let h1 = h0 + heat_h;
    let s0 = if with_notes { h1 + gap + title_h } else { h1 };
    let s1 = if with_notes { s0 + strip_h } else { h1 };
    let height = (s1 + 6.0).trunc();
    let mut svg = Svg::new(height, &tr.t("sec-label", &[]), Margin { left: 56.0, right: 74.0, top: y, bottom: height - s1 });
    let (sl, sr, st) = (svg.l, svg.r, svg.t);

    // 区間の区切り(x の位置)
    let bounds = with_notes.then(|| bounds_by_notes(&ns, &med, total_km));
    let xb: Vec<f64> = match &bounds {
        Some(b) => b.iter().map(|km| sl + (sr - sl) * km / total_km).collect(),
        None => (0..=ns.len()).map(|i| sl + (sr - sl) * i as f64 / ns.len() as f64).collect(),
    };

    // 区間の見出しと、ツールチップ(区間ごとの触れる範囲)
    for (i, k) in ns.iter().enumerate() {
        let (xa, xz) = (xb[i], xb[i + 1]);
        svg.add(format!(r#"<text class="tick" x="{:.1}" y="{:.1}" text-anchor="middle">S{k}</text>"#, (xa + xz) / 2.0, st - 12.0));
        let mut tip = format!("S{k}");
        if let Some(b) = &bounds {
            let (a, z) = (b[i], b[i + 1]);
            let inside: Vec<&Corner> = cs.iter().filter(|c| a <= c.km && c.km < z).collect();
            tip += &tr.t(
                "sec-tip-range",
                &[
                    ("a", txt(format!("{a:.1}"))),
                    ("z", txt(format!("{z:.1}"))),
                    ("n", int_arg(inside.len() as i64)),
                    ("h", int_arg(inside.iter().filter(|c| c.angle >= HAIRPIN).count() as i64)),
                ],
            );
            let cnt = hazard_counts(&hz, a, z);
            if !cnt.is_empty() {
                tip += &format!("\n{}", hazard_count_list(tr, &cnt));
            }
        }
        tip += &format!(
            "\n{}",
            tr.t(
                "sec-tip-section",
                &[
                    ("gain", txt(format!("{:.3}", gain[k]))),
                    ("med", txt(fmt_t(med[k], false))),
                    ("best", txt(fmt_t(best[k], false))),
                    ("n", int_arg(latest.n)),
                    ("d", txt(fmt_d(latest.splits[k] - ref_run.splits[k]))),
                ],
            )
        );
        svg.add(format!(
            r#"<rect class="hit" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" {}/>"#,
            xa,
            st - 24.0,
            xz - xa,
            s1 - st + 24.0,
            tip_attr(&tip)
        ));
    }
    // 区切り線は各段のグラフの範囲だけに引く(推定なので破線)
    let mut spans = vec![(d0, d1), (g0, g1), (h0, h1)];
    if with_notes {
        spans.push((s0, s1));
    }
    for xa in &xb[1..xb.len() - 1] {
        for (ya, yz) in &spans {
            svg.add(format!(
                r#"<line x1="{xa:.1}" x2="{xa:.1}" y1="{ya:.1}" y2="{yz:.1}" stroke-dasharray="3 3" style="stroke: var(--text-secondary); opacity: .55" pointer-events="none"/>"#
            ));
        }
    }
    let title = |svg: &mut Svg, y_top: f64, text: &str| {
        svg.add(format!(r#"<text class="paneltitle" x="{}" y="{:.1}">{}</text>"#, sl - 48.0, y_top - 4.0, esc(text)));
    };

    // 1. どこで差がついたか(自己ベストとの累積の差)
    title(&mut svg, d0, &tr.t("sec-title-delta", &[("n", int_arg(ref_run.n)), ("time", txt(fmt_t(ref_run.time, false)))]));
    let cum = |sp: &BTreeMap<i64, f64>| -> Vec<f64> {
        let (mut a, mut b, mut out) = (0.0, 0.0, vec![0.0]);
        for k in &ns {
            a += sp[k];
            b += ref_run.splits[k];
            out.push(a - b);
        }
        out
    };
    let lines: Vec<(&Run, Vec<f64>)> = shown.iter().map(|r| (*r, cum(&r.splits))).collect();
    let ideal = cum(&best);
    let mut allv: Vec<f64> = lines.iter().flat_map(|(_, c)| c.iter().copied()).collect();
    allv.extend(ideal.iter().copied());
    allv.push(0.0);
    let lo0 = allv.iter().copied().fold(f64::INFINITY, f64::min);
    let hi0 = allv.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let pad = ((hi0 - lo0) * 0.1).max(0.2);
    let (lo, hi) = (lo0 - pad, hi0 + pad);
    let yd = |v: f64| d0 + delta_h * (hi - v) / (hi - lo);
    for t in ticks(lo, hi, 4.0) {
        if t != 0.0 {
            svg.add(format!(
                r#"<line class="gridline" x1="{sl}" x2="{sr}" y1="{y:.1}" y2="{y:.1}"/><text class="tick" x="{x}" y="{ty:.1}" text-anchor="end">{}</text>"#,
                fmt_g(t, true),
                y = yd(t),
                x = sl - 6.0,
                ty = yd(t) + 4.0
            ));
        } else {
            svg.add(format!(
                r#"<text class="tick" x="{x}" y="{ty:.1}" text-anchor="end">0</text>"#,
                x = sl - 6.0,
                ty = yd(t) + 4.0
            ));
        }
    }
    svg.add(format!(
        r#"<line x1="{sl}" x2="{sr}" y1="{y:.1}" y2="{y:.1}" stroke="var(--text-secondary)" stroke-width="1.5"/>"#,
        y = yd(0.0)
    ));
    // 古い走行(灰色)を先に、直近を上に重ねる
    let mut ordered: Vec<&(&Run, Vec<f64>)> = lines.iter().filter(|(r, _)| r.id != latest.id).collect();
    ordered.extend(lines.iter().filter(|(r, _)| r.id == latest.id));
    for (r, c) in ordered {
        let is_latest = r.id == latest.id;
        let pts: Vec<(f64, f64)> = c.iter().enumerate().map(|(i, v)| (xb[i], yd(*v))).collect();
        svg.add(path(&pts, 1, false, false, !is_latest));
        for (i, v) in c.iter().enumerate().skip(1) {
            let tip = tr.t(
                "sec-tip-delta",
                &[
                    ("n", int_arg(r.n)),
                    ("date", txt(head(&when(tr, &r.taken_at), 10))),
                    ("k", int_arg(ns[i - 1])),
                    ("sec", txt(fmt_d(*v))),
                    ("time", txt(fmt_t(r.splits[&ns[i - 1]], false))),
                ],
            );
            if is_latest {
                svg.add(point(xb[i], yd(*v), 1, &tip, Some(&run_url(r.id)), 4.0, false));
            } else {
                svg.add(format!(
                    r#"<g><circle class="hit" cx="{:.1}" cy="{:.1}" r="8" {} data-href="{}"/><circle class="dot ctx" cx="{:.1}" cy="{:.1}" r="2.5"/></g>"#,
                    xb[i],
                    yd(*v),
                    tip_attr(&tip),
                    esc(&run_url(r.id)),
                    xb[i],
                    yd(*v)
                ));
            }
        }
    }
    let ideal_pts: Vec<(f64, f64)> = ideal.iter().enumerate().map(|(i, v)| (xb[i], yd(*v))).collect();
    svg.add(path(&ideal_pts, 8, true, false, false));
    let mut ends: Vec<(f64, (String, &str))> = lines
        .iter()
        .map(|(r, c)| {
            let is_latest = r.id == latest.id;
            let text = if is_latest {
                tr.t("sec-endlabel-latest", &[("n", int_arg(r.n))])
            } else {
                tr.t("sec-endlabel-run", &[("n", int_arg(r.n))])
            };
            (yd(c[c.len() - 1]), (text, if is_latest { "latest" } else { "ctx" }))
        })
        .collect();
    ends.push((yd(ideal[ideal.len() - 1]), (tr.t("sec-ideal", &[]), "ideal")));
    for (ly, (text, kind)) in end_labels(ends, d0 + 4.0, d1, 13.0) {
        svg.add(format!(r#"<text class="endlabel {kind}" x="{}" y="{:.1}">{}</text>"#, sr + 6.0, ly + 4.0, esc(&text)));
    }

    // 2. どこを詰めると縮むか(区間ごとの伸びしろ)
    title(&mut svg, g0, &tr.t("sec-title-gain", &[]));
    let mx = gain.values().copied().fold(f64::NEG_INFINITY, f64::max);
    let mx = if mx == 0.0 { 1.0 } else { mx };
    let yg = |v: f64| g1 - (gain_h - 22.0) * v / mx;
    svg.add(format!(
        r#"<line class="axis" x1="{sl}" x2="{sr}" y1="{g1:.1}" y2="{g1:.1}"/><text class="tick" x="{x}" y="{ty:.1}" text-anchor="end">0</text>"#,
        x = sl - 6.0,
        ty = g1 + 4.0
    ));
    for (i, k) in ns.iter().enumerate() {
        let (xa, xz) = (xb[i], xb[i + 1]);
        let w = xz - xa;
        let pd = (w * 0.15).min(6.0);
        let yy = yg(gain[k]);
        let is_top = top.contains(k);
        let color = if is_top { "var(--series-2)" } else { "var(--series-1)" };
        svg.add(format!(
            r#"<rect x="{:.1}" y="{yy:.1}" width="{:.1}" height="{:.1}" rx="2" style="fill: {color}" pointer-events="none"/>"#,
            xa + pd,
            (w - 2.0 * pd).max(1.0),
            (g1 - yy).max(1.0)
        ));
        let top = tr.t("sec-top", &[]);
        let label = format!("{:.1}{}", gain[k], if is_top { format!(" {top}") } else { String::new() });
        let fw = if is_top { r#" font-weight="700""# } else { "" };
        if w >= if is_top { 46.0 } else { 26.0 } {
            svg.add(format!(
                r#"<text class="val" x="{:.1}" y="{:.1}" text-anchor="middle"{fw} pointer-events="none">{label}</text>"#,
                (xa + xz) / 2.0,
                yy - 4.0
            ));
        } else if is_top {
            svg.add(format!(
                r#"<text class="val" x="{:.1}" y="{:.1}" text-anchor="middle" font-weight="700" pointer-events="none">{top}</text>"#,
                (xa + xz) / 2.0,
                yy - 4.0
            ));
        }
    }

    // 3. 走行ごとの区間ロス(直近の走行と中央値)
    title(&mut svg, h0, &tr.t("sec-title-loss", &[]));
    let all_losses: Vec<f64> = comp.iter().flat_map(|r| ns.iter().map(|k| r.splits[k] - best[k])).collect();
    let th = heat_thresholds(&all_losses);
    let heat_cell = |yy: f64, i: usize, loss: f64, tip: &str, href: Option<&str>| -> String {
        let b = heat_bin(loss, &th);
        let h = href.map(|h| format!(r#" data-href="{}""#, esc(h))).unwrap_or_default();
        let mut out = format!(
            r#"<rect class="hit cellr" x="{:.1}" y="{yy:.1}" width="{:.1}" height="{}" style="fill: {}" {}{h}/>"#,
            xb[i] + 1.0,
            (xb[i + 1] - xb[i] - 2.0).max(1.0),
            row_h - 2.0,
            SEQ[b],
            tip_attr(tip)
        );
        if b == 0 {
            out += &format!(
                r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="9" style="fill: #191919" pointer-events="none">★</text>"#,
                (xb[i] + xb[i + 1]) / 2.0,
                yy + row_h - 4.0
            );
        }
        out
    };
    for (j, r) in rows.iter().enumerate() {
        let yy = h0 + j as f64 * row_h;
        let is_pb = r.id == ref_run.id;
        let fw = if is_pb { r#" font-weight="700""# } else { "" };
        svg.add(format!(
            r#"<text class="tick" x="{}" y="{:.1}" text-anchor="end" style="font-size: 9.5px"{fw}>{}</text>"#,
            sl - 6.0,
            yy + row_h - 2.5,
            tr.t("sec-row-label", &[("n", int_arg(r.n))])
        ));
        if is_pb {
            svg.add(format!(r#"<rect x="{}" y="{yy:.1}" width="2.5" height="{}" style="fill: var(--accent)"/>"#, sl - 3.0, row_h - 2.0));
        }
        for (i, k) in ns.iter().enumerate() {
            let loss = r.splits[k] - best[k];
            let tip = tr.t(
                "sec-tip-loss",
                &[
                    ("n", int_arg(r.n)),
                    ("date", txt(head(&when(tr, &r.taken_at), 10))),
                    ("k", int_arg(*k)),
                    ("time", txt(fmt_t(r.splits[k], false))),
                    ("best", txt(fmt_t(best[k], false))),
                    ("loss", txt(format!("{loss:.3}"))),
                ],
            );
            svg.add(heat_cell(yy, i, loss, &tip, Some(&run_url(r.id))));
        }
    }
    let yy = h0 + rows.len() as f64 * row_h + 4.0;
    svg.add(format!(
        r#"<text class="tick" x="{}" y="{:.1}" text-anchor="end" font-weight="700">{}</text>"#,
        sl - 6.0,
        yy + row_h - 3.0,
        tr.t("sec-median", &[])
    ));
    for (i, k) in ns.iter().enumerate() {
        let m = median(&comp.iter().map(|r| r.splits[k] - best[k]).collect::<Vec<_>>());
        let tip = tr.t(
            "sec-tip-median",
            &[("k", int_arg(*k)), ("n", int_arg(comp.len() as i64)), ("loss", txt(format!("{m:.3}")))],
        );
        svg.add(heat_cell(yy, i, m, &tip, None));
    }

    // 4. コーナーの帯(下の段に注意する要素の印)
    if with_notes {
        title(&mut svg, s0, &tr.t("sec-title-strip", &[]));
        draw_strip(tr, &mut svg, &cs, s0, strip_h, total_km, Some(&hz));
    }

    Some(Compare {
        svg: svg.render(),
        with_notes,
        latest: LatestView { n: latest.n },
        n_lines: shown.len(),
        ideal: ideal_sum(&best),
        top: top.iter().map(|k| TopGain { n: *k, gain: gain[k] }).collect(),
        total: py_sum(gain.values().copied()),
        heat_legend: heat_legend(tr, &th),
        n_rows: rows.len(),
        n_runs: comp.len(),
        ns,
        gain,
        ref_run,
        latest_run: latest.clone(),
        bounds,
        corners: cs,
        hazards: hz,
        total_km,
    })
}

/// 区間ベストの合計(理想のタイム)。
fn ideal_sum(best: &BTreeMap<i64, f64>) -> f64 {
    py_sum(best.values().copied())
}

/// 区間 k の性格(ペースノートから)→ (短い名前, 見直すこと, 根拠の数値)。ペースノートが無ければ空。
/// 名前は地形の性格(高速/コーナーが多い)と、コース平均より多い注意する要素を組み合わせる。
pub fn section_kind(tr: Tr, cp: &Compare, k: i64) -> (String, String, String) {
    let empty = (String::new(), String::new(), String::new());
    let Some(bounds) = &cp.bounds else { return empty };
    if !cp.with_notes {
        return empty;
    }
    let Some(i) = cp.ns.iter().position(|x| *x == k) else { return empty };
    let (a, b) = (bounds[i], bounds[i + 1]);
    let (cs, total, hz) = (&cp.corners, cp.total_km, &cp.hazards);
    let span = (b - a).max(1e-9);
    let fast: f64 = py_sum(
        fast_zones(cs, total)
            .iter()
            .map(|(z0, z1)| 0.0_f64.max(b.min(*z1) - a.max(*z0))),
    ) / span;
    let inside = cs.iter().filter(|c| a <= c.km && c.km < b).count();
    let dens = inside as f64 / span;
    let avg = cs.len() as f64 / total;
    let cnt = hazard_counts(hz, a, b);
    // コース平均より多い注意する要素(多い順)
    let mut over: Vec<(f64, &str, usize)> = Vec::new();
    for (kind, n) in &cnt {
        let course = hz.iter().filter(|h| h.kind == *kind).count() as f64 / total;
        let ratio = if course != 0.0 { (*n as f64 / span) / course } else { 0.0 };
        if *n >= 2 && ratio >= HAZARD_RATIO {
            over.push((ratio, *kind, *n));
        }
    }
    over.sort_by(|x, y| y.0.total_cmp(&x.0).then(y.1.cmp(x.1)).then(y.2.cmp(&x.2)));
    let detail = tr.t(
        "kind-detail",
        &[
            ("a", txt(format!("{a:.1}"))),
            ("b", txt(format!("{b:.1}"))),
            ("fast", txt(pct(fast))),
            ("dens", txt(format!("{dens:.0}"))),
            ("avg", txt(format!("{avg:.0}"))),
        ],
    ) + &if cnt.is_empty() { String::new() } else { format!("\n{}", hazard_count_list(tr, &cnt)) };
    let (mut base, mut todo) = (String::new(), String::new());
    if fast >= 0.6 {
        base = tr.t("kind-fast", &[]);
        todo = tr.t("kind-todo-fast", &[]);
    } else if dens >= avg * 1.25 {
        base = tr.t("kind-corners", &[]);
        todo = tr.t("kind-todo-corners", &[]);
    }
    if let Some((_, kind, _)) = over.first() {
        let hname = txt(hazard_name(tr, kind));
        let name = if base.is_empty() {
            tr.t("kind-many", &[("name", hname)])
        } else {
            tr.t("kind-combined", &[("base", txt(&base)), ("name", hname)])
        };
        return (name, hazard_todo(tr, kind), detail);
    }
    if !base.is_empty() {
        return (base, todo, detail);
    }
    if let Some((_, n)) = cnt.iter().find(|(kk, _)| *kk == "hp") {
        return (tr.t("kind-hairpins", &[("n", int_arg(*n as i64))]), hazard_todo(tr, "hp"), detail);
    }
    (String::new(), String::new(), detail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Lang;

    #[test]
    fn heat_bins_and_thresholds() {
        let th = heat_thresholds(&[0.0, 0.1, 0.2, 0.4, 0.9, 2.0, 3.0]);
        assert_eq!(th.len(), 4);
        assert_eq!(heat_bin(0.0, &th), 0);
        assert_eq!(heat_bin(0.0001, &th), 0);
        assert_eq!(heat_bin(th[3] + 1.0, &th), 5);
        assert_eq!(heat_thresholds(&[]), vec![0.5, 1.0, 2.0, 5.0]);
        let legend = heat_legend(Tr(Lang::Ja), &[0.5, 1.0, 2.0, 5.0]);
        assert_eq!(legend[1].1, "〜0.5秒");
        assert_eq!(legend[5].1, "5秒〜");
        let legend = heat_legend(Tr(Lang::En), &[0.5, 1.0, 2.0, 5.0]);
        assert_eq!(legend[1].1, "up to 0.5 s");
        assert_eq!(legend[5].1, "5 s and over");
    }
}
