//! 安定性(Python 版 charts.py の stats・histogram・split_box・verdict_consistency)。
//! 中央値・ばらつき・ベスト +3% 以内の割合・ペナルティ率、タイムの分布、区間ごとのばらつき(箱ひげ)と、見直す点。

use serde::Serialize;

use super::fmt::{fmt_g, fmt_t, pct};
use super::runs::Run;
use super::sections::{section_kind, Compare};
use super::stats::{first_max_by, median, nice_step, py_sum, quantile, ticks};
use super::svg::{tip_attr, Margin, Svg};
use super::verdict::{item, verdict, Item, Verdict};
use crate::i18n::{int_arg, s as txt, Tr};

/// 中央値より、これ以上遅い走行を「大きく崩れた走行」とする。
const CRASH: f64 = 0.05;
/// タイムのばらつき: 走行の数。
pub const MIN_CONSIST: usize = 5;
/// 区間ごとのばらつき・見直す点の区間の癖: 全区間がそろった走行の数。
pub const MIN_SPLIT_SPREAD: usize = 6;

/// 安定性の数字(タブの一番上のタイル)。
#[derive(Serialize)]
pub struct Stats {
    pub n: usize,
    pub best: f64,
    pub median: f64,
    pub stdev: f64,
    pub iqr: f64,
    pub penalty_rate: f64,
    pub penalty_total: f64,
    pub near_rate: f64,
}

pub fn stats(runs: &[Run]) -> Option<Stats> {
    if runs.is_empty() {
        return None;
    }
    let t: Vec<f64> = runs.iter().map(|r| r.time).collect();
    let best = t.iter().copied().fold(f64::INFINITY, f64::min);
    let pen: Vec<&Run> = runs.iter().filter(|r| r.penalty > 0.0005).collect();
    let near = runs.iter().filter(|r| r.time <= best * 1.03).count();
    let n = runs.len();
    let stdev = if n > 1 {
        // Python の pstdev は途中を正確な有理数で計算する。ここは倍精度で同じ式を使う(表示は小数 1 桁)
        let mean = t.iter().sum::<f64>() / n as f64;
        (t.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n as f64).sqrt()
    } else {
        0.0
    };
    Some(Stats {
        n,
        best,
        median: median(&t),
        stdev,
        iqr: if n > 1 { quantile(&t, 0.75) - quantile(&t, 0.25) } else { 0.0 },
        penalty_rate: pen.len() as f64 / n as f64,
        penalty_total: py_sum(pen.iter().map(|r| r.penalty)),
        near_rate: near as f64 / n as f64,
    })
}

#[derive(Serialize)]
pub struct Histogram {
    pub svg: String,
    pub width: f64,
}

/// タイムの分布。自己ベストと中央値に線を引く。大きく外れた走行(上位 10% の遅さ)は右端の 1 本にまとめる。
pub fn histogram(tr: Tr, runs: &[Run]) -> Option<Histogram> {
    if runs.len() < 3 {
        return None;
    }
    let mut t: Vec<f64> = runs.iter().map(|r| r.time).collect();
    t.sort_by(|a, b| a.total_cmp(b));
    let best = t[0];
    let med = median(&t);
    let cap = if t.len() >= 10 { quantile(&t, 0.9) } else { t[t.len() - 1] };
    let width = if cap > best { nice_step(cap - best, 10.0) } else { 1.0 };
    let lo = (best / width) as i64 as f64 * width;
    let nb = ((cap - lo) / width) as i64 as usize + 1;
    let mut bins = vec![0_usize; nb];
    let mut over = 0_usize;
    for v in &t {
        if *v > cap + 1e-9 {
            over += 1;
        } else {
            let idx = (((v - lo) / width) as i64 as usize).min(nb - 1);
            bins[idx] += 1;
        }
    }
    let mut cols = bins;
    if over > 0 {
        cols.push(over);
    }
    let mut svg = Svg::new(240.0, &tr.t("cons-label-dist", &[]), Margin { left: 40.0, ..Margin::DEFAULT });
    let mx = *cols.iter().max().expect("1 つ以上") as f64;
    let bw = (svg.r - svg.l) / cols.len() as f64;
    let (st, sb, sl) = (svg.t, svg.b, svg.l);
    let y = |c: f64| sb - (sb - st) * c / mx;
    for tk in ticks(0.0, mx, 4.0) {
        if tk.fract() == 0.0 {
            svg.hgrid(y(tk), &(tk as i64).to_string());
        }
    }
    svg.baseline(None);
    let last = cols.len() - 1;
    for (i, c) in cols.iter().enumerate() {
        let xx = sl + i as f64 * bw;
        let is_over = over > 0 && i == last;
        let a = lo + i as f64 * width;
        let label = if is_over {
            tr.t("cons-hist-slower", &[("t", txt(fmt_t(cap, false)))])
        } else {
            tr.t("cons-hist-range", &[("a", txt(fmt_t(a, false))), ("b", txt(fmt_t(a + width, false)))])
        };
        if *c > 0 {
            svg.add(format!(
                r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="3" style="fill: var(--series-{})"/>"#,
                xx + 1.0,
                y(*c as f64),
                bw - 2.0,
                sb - y(*c as f64),
                if is_over { 2 } else { 1 }
            ));
        }
        svg.add(format!(
            r#"<rect class="hit" x="{:.1}" y="{}" width="{:.1}" height="{}" {}/>"#,
            xx,
            st,
            bw,
            sb - st,
            tip_attr(&format!("{label}\n{}", tr.t("runs-count", &[("n", int_arg(*c as i64))])))
        ));
        let step = (cols.len() / 6).max(1);
        if i % step == 0 && !is_over {
            let full = fmt_t(a, false);
            let text = if full.ends_with(".000") { fmt_t(a, true) } else { fmt_t(a, true)[..full.len() - 2].to_string() };
            svg.vtick(xx, &text, None);
        }
    }
    if over > 0 {
        svg.vtick(svg.r - bw / 2.0, &tr.t("cons-hist-over", &[]), None);
    }
    for (v, name) in [(best, tr.t("cons-best", &[])), (med, tr.t("cons-median", &[]))] {
        let xx = sl + (v - lo) / width * bw;
        svg.add(format!(
            r#"<line x1="{xx:.1}" x2="{xx:.1}" y1="{st}" y2="{sb}" stroke="var(--text-primary)" stroke-width="1.5" stroke-dasharray="3 3"/><text class="val" x="{:.1}" y="{}">{}</text>"#,
            xx + 4.0,
            st + 10.0,
            tr.t("cons-marker", &[("name", txt(&name)), ("time", txt(fmt_t(v, false)))])
        ));
    }
    Some(Histogram { svg: svg.render(), width })
}

#[derive(Serialize, Clone)]
pub struct SplitStat {
    pub n: i64,
    pub q1: f64,
    pub med: f64,
    pub q3: f64,
    pub p90: f64,
}

#[derive(Serialize)]
pub struct SplitBox {
    pub svg: String,
    pub widest: SplitStat,
    pub n_runs: usize,
}

/// 区間ごとのばらつき(箱ひげ)。区間ベストからのロスで比べる。箱が長い区間ほど、走りが安定していない。
pub fn split_box(tr: Tr, runs: &[Run]) -> Option<SplitBox> {
    let comp: Vec<&Run> = runs.iter().filter(|r| r.complete).collect();
    if comp.len() < 4 {
        return None;
    }
    let ns: Vec<i64> = comp[0].splits.keys().copied().collect();
    let data: Vec<SplitStat> = ns
        .iter()
        .map(|k| {
            let vals: Vec<f64> = comp.iter().map(|r| r.splits[k]).collect();
            let b = vals.iter().copied().fold(f64::INFINITY, f64::min);
            let loss: Vec<f64> = vals.iter().map(|v| v - b).collect();
            SplitStat {
                n: *k,
                q1: quantile(&loss, 0.25),
                med: quantile(&loss, 0.5),
                q3: quantile(&loss, 0.75),
                p90: quantile(&loss, 0.9),
            }
        })
        .collect();
    let hi0 = data.iter().map(|d| d.p90).fold(f64::NEG_INFINITY, f64::max) * 1.1;
    let hi = if hi0 == 0.0 { 1.0 } else { hi0 };
    let mut svg = Svg::new(260.0, &tr.t("cons-label-splits", &[]), Margin { left: 48.0, ..Margin::DEFAULT });
    let (st, sb, sl, sr) = (svg.t, svg.b, svg.l, svg.r);
    let y = |v: f64| sb - (sb - st) * v.min(hi) / hi;
    for t in ticks(0.0, hi, 5.0) {
        svg.hgrid(y(t), &tr.t("cons-seconds", &[("v", txt(fmt_g(t, false)))]));
    }
    svg.baseline(None);
    let cw = (sr - sl) / ns.len() as f64;
    for (i, d) in data.iter().enumerate() {
        let cx = sl + cw * (i as f64 + 0.5);
        let bw = (28.0_f64).min(cw * 0.5);
        let tip = tr.t(
            "cons-tip-split",
            &[
                ("k", int_arg(d.n)),
                ("med", txt(format!("{:.2}", d.med))),
                ("q1", txt(format!("{:.2}", d.q1))),
                ("q3", txt(format!("{:.2}", d.q3))),
                ("p90", txt(format!("{:.2}", d.p90))),
            ],
        );
        svg.add(format!(
            r#"<line x1="{cx:.1}" x2="{cx:.1}" y1="{:.1}" y2="{:.1}" stroke="var(--text-secondary)" stroke-width="1.5"/><rect x="{:.1}" y="{:.1}" width="{bw:.1}" height="{:.1}" rx="3" style="fill: var(--series-1)" fill-opacity="0.85"/><line x1="{:.1}" x2="{:.1}" y1="{:.1}" y2="{:.1}" stroke="var(--surface-1)" stroke-width="2.5"/><rect class="hit" x="{:.1}" y="{st}" width="{cw:.1}" height="{}" {}/>"#,
            y(d.p90),
            y(0.0),
            cx - bw / 2.0,
            y(d.q3),
            (y(d.q1) - y(d.q3)).max(2.0),
            cx - bw / 2.0,
            cx + bw / 2.0,
            y(d.med),
            y(d.med),
            cx - cw / 2.0,
            sb - st,
            tip_attr(&tip)
        ));
        svg.vtick(cx, &format!("S{}", d.n), None);
    }
    let mut widest = &data[0];
    for d in &data {
        if d.q3 - d.q1 > widest.q3 - widest.q1 {
            widest = d;
        }
    }
    Some(SplitBox { svg: svg.render(), widest: widest.clone(), n_runs: comp.len() })
}

/// 安定性の総評: ばらつきの大きさ(四分位範囲 ÷ 中央値)と、その原因から見直す点を最大 2 つ。
/// 原因の候補(優先順): ① ペナルティ(除くと幅が 25% 以上縮む) ② 崩れた走行が同じ区間に集中
/// ③ 走るたびの差が最も大きい区間 ④ ペナルティが 3 割以上 ⑤ 崩れる区間が決まっていない。
pub fn verdict_consistency(tr: Tr, runs: &[Run], st: Option<&Stats>, bx: Option<&SplitBox>, cp: Option<&Compare>) -> Option<Verdict> {
    let st = st?;
    if st.n < MIN_CONSIST {
        return Some(verdict(
            tr.t("cons-few-head", &[]),
            vec![],
            Some(tr.t("cons-few-note", &[("min", int_arg(MIN_CONSIST as i64)), ("n", int_arg(st.n as i64))])),
        ));
    }
    let ratio = if st.median != 0.0 { st.iqr / st.median } else { 0.0 };
    let head = if ratio < 0.015 {
        tr.t("cons-head-stable", &[])
    } else if ratio < 0.04 {
        tr.t("cons-head-some", &[])
    } else {
        tr.t("cons-head-wide", &[])
    };
    let head_detail = tr.t(
        "cons-head-detail",
        &[
            ("iqr", txt(format!("{:.1}", st.iqr))),
            ("ratio", txt(format!("{:.1}", ratio * 100.0))),
            ("near", txt(pct(st.near_rate))),
        ],
    );
    let name = |k: i64| {
        let (kind, _, _) = section_kind_of(tr, cp, k);
        if kind.is_empty() { format!("S{k}") } else { format!("S{k}({kind})") }
    };
    let mut tips: Vec<(u8, Item)> = Vec::new();

    let pen: Vec<&Run> = runs.iter().filter(|r| r.penalty > 0.0005).collect();
    if !pen.is_empty() {
        let mut clean: Vec<f64> = runs.iter().map(|r| r.time - r.penalty).collect();
        clean.sort_by(|a, b| a.total_cmp(b));
        let iqr_clean = quantile(&clean, 0.75) - quantile(&clean, 0.25);
        let shrink = if st.iqr != 0.0 { 1.0 - iqr_clean / st.iqr } else { 0.0 };
        let avg = py_sum(pen.iter().map(|r| r.penalty)) / pen.len() as f64;
        let detail = tr.t(
            "cons-pen-detail",
            &[
                ("total", int_arg(st.n as i64)),
                ("cnt", int_arg(pen.len() as i64)),
                ("avg", txt(format!("{avg:.1}"))),
                ("iqr", txt(format!("{:.1}", st.iqr))),
                ("clean", txt(format!("{iqr_clean:.1}"))),
            ],
        );
        if shrink >= 0.25 {
            tips.push((0, item(tr.t("cons-pen-main", &[]), detail)));
        } else if pen.len() as f64 / st.n as f64 >= 0.3 {
            tips.push((3, item(tr.t("cons-pen-minor", &[]), detail)));
        }
    }

    let comp: Vec<&Run> = runs.iter().filter(|r| r.complete).collect();
    let mut crash_k: Option<i64> = None;
    if comp.len() >= MIN_SPLIT_SPREAD {
        let med_t = median(&comp.iter().map(|r| r.time).collect::<Vec<_>>());
        let ns: Vec<i64> = comp[0].splits.keys().copied().collect();
        let med_s: Vec<(i64, f64)> = ns
            .iter()
            .map(|k| (*k, median(&comp.iter().map(|r| r.splits[k]).collect::<Vec<_>>())))
            .collect();
        let med_of = |k: i64| med_s.iter().find(|(x, _)| *x == k).map_or(0.0, |(_, m)| *m);
        let crashes: Vec<&Run> = comp.iter().copied().filter(|r| r.time > med_t * (1.0 + CRASH)).collect();
        if crashes.len() >= 2 {
            // 崩れた区間の数え方(最初に出てきた順。同数なら先に数えた区間)
            let mut tally: Vec<(i64, usize)> = Vec::new();
            for r in &crashes {
                let k = *first_max_by(&ns, |x| r.splits[x] - med_of(*x)).expect("区間がある");
                match tally.iter_mut().find(|(x, _)| *x == k) {
                    Some(t) => t.1 += 1,
                    None => tally.push((k, 1)),
                }
            }
            let (k, cnt) = *first_max_by(&tally, |t| t.1).expect("崩れた走行がある");
            let detail = tr.t(
                "cons-crash-detail",
                &[
                    ("pct", txt(pct(CRASH))),
                    ("n", int_arg(comp.len() as i64)),
                    ("cnt", int_arg(crashes.len() as i64)),
                ],
            );
            if cnt >= 2 && cnt as f64 / crashes.len() as f64 >= 0.4 {
                crash_k = Some(k);
                let (_, _, kd) = section_kind_of(tr, cp, k);
                let kd_line = if kd.is_empty() { String::new() } else { format!("\n{kd}") };
                tips.push((
                    1,
                    item(
                        tr.t("cons-crash-head", &[("name", txt(name(k)))]),
                        tr.t("cons-crash-tip", &[("detail", txt(detail)), ("cnt", int_arg(cnt as i64)), ("k", int_arg(k))]) + &kd_line,
                    ),
                ));
            } else {
                tips.push((4, item(tr.t("cons-crash-none", &[]), detail)));
            }
        }
    }
    if let Some(bx) = bx {
        if bx.n_runs >= MIN_SPLIT_SPREAD && Some(bx.widest.n) != crash_k {
            let w = &bx.widest;
            let (kind, todo, kd) = section_kind_of(tr, cp, w.n);
            let how = if kind.is_empty() { tr.t("cons-how-none", &[]) } else { todo };
            let kd_line = if kd.is_empty() { String::new() } else { format!("\n{kd}") };
            tips.push((
                2,
                item(
                    tr.t("cons-widest-head", &[("name", txt(name(w.n))), ("how", txt(how))]),
                    tr.t("cons-widest-detail", &[("q1", txt(format!("{:.1}", w.q1))), ("q3", txt(format!("{:.1}", w.q3)))]) + &kd_line,
                ),
            ));
        }
    }
    tips.sort_by_key(|t| t.0);
    let mut items: Vec<Option<Item>> = tips.into_iter().map(|(_, t)| Some(t)).collect();
    if items.is_empty() && ratio >= 0.015 {
        items.push(Some(item(tr.t("cons-rhythm", &[]), "")));
    }
    let mut v = verdict(head, items, None);
    v.head_detail = Some(head_detail);
    Some(v)
}

/// 区間の性格。ペースノートが無いときは空(cp が無くても呼べる)。
fn section_kind_of(tr: Tr, cp: Option<&Compare>, k: i64) -> (String, String, String) {
    match cp {
        Some(cp) => section_kind(tr, cp, k),
        None => (String::new(), String::new(), String::new()),
    }
}
