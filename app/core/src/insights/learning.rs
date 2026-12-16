//! 学習曲線(Python 版 insights.py の learning)。何本目で、その組の自己ベストにどれだけ近づくか。
//! MIN_LEARN_RUNS 本以上走った組だけ使い、本数ごとの中央値をつなぐ。
//! 太い線 = その本数までの最速(ペースをつかむ速さ)。破線 = その 1 本のタイム(ミスやペナルティでぶれる)。

use serde::Serialize;

use super::{Combo, LEARN_MAX, MIN_LEARN_AT, MIN_LEARN_RUNS, NEAR};
use crate::charts::fmt::{esc, fmt_g};
use crate::charts::stats::{median, quantile, ticks};
use crate::charts::svg::{end_labels, path, point, Margin, Svg};
use crate::charts::verdict::{item, verdict, Item, Verdict};
use crate::i18n::{int_arg, s as txt, Tr};

#[derive(Serialize)]
pub struct Learning {
    pub svg: String,
    pub verdict: Verdict,
    pub n: usize,
    /// 3% 以内に入る本数(目安)。届かなければ None
    pub reach: Option<usize>,
}

/// 組 1 つぶんの曲線: 本数ごとの自己ベストとの差(率)と、その本数までの最速の差(率)。
struct Curve {
    each: Vec<f64>,
    so_far: Vec<f64>,
}

/// 学習曲線を出す(Python の learning)。組が 3 未満、または 3 本未満しか描けないなら None。
pub fn learning(tr: Tr, combos: &[Combo]) -> Option<Learning> {
    let mut curves: Vec<Curve> = Vec::new();
    for c in combos {
        let ts: Vec<f64> = c.runs.iter().map(|r| r.time).collect();
        if ts.len() < MIN_LEARN_RUNS {
            continue;
        }
        let best = ts.iter().copied().fold(f64::INFINITY, f64::min);
        let each: Vec<f64> = ts.iter().map(|t| (t - best) / best).collect();
        let mut so_far = Vec::with_capacity(each.len());
        let mut running = f64::INFINITY;
        for e in &each {
            running = running.min(*e);
            so_far.push(running);
        }
        curves.push(Curve { each, so_far });
    }
    if curves.len() < 3 {
        return None;
    }
    // 本数ごとの中央値と帯(組が MIN_LEARN_AT 以上ある本数まで)
    let mut med: Vec<f64> = Vec::new();
    let mut med_each: Vec<f64> = Vec::new();
    let mut band: Vec<(f64, f64, usize)> = Vec::new();
    for i in 0..LEARN_MAX {
        let rows: Vec<(f64, f64)> = curves.iter().filter(|c| c.each.len() > i).map(|c| (c.each[i], c.so_far[i])).collect();
        if rows.len() < MIN_LEARN_AT {
            break;
        }
        let fs: Vec<f64> = rows.iter().map(|(_, f)| *f).collect();
        let es: Vec<f64> = rows.iter().map(|(e, _)| *e).collect();
        med.push(median(&fs));
        med_each.push(median(&es));
        band.push((quantile(&fs, 0.25), quantile(&fs, 0.75), rows.len()));
    }
    if med.len() < 3 {
        return None;
    }
    let n = med.len();
    let mut svg = Svg::new(320.0, &tr.t("learn-label", &[]), Margin { left: 56.0, right: 130.0, top: 16.0, bottom: 40.0 });
    let band_top = band.iter().map(|b| b.1).fold(f64::NEG_INFINITY, f64::max);
    let each_top = med_each.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let ymax = (band_top.max(each_top) * 1.2).min(0.3);
    let (l, r, t, b) = (svg.l, svg.r, svg.t, svg.b);
    let x_of = |i: usize| l + (r - l) * i as f64 / (n - 1) as f64;
    let y_of = |v: f64| b - (b - t) * v.min(ymax) / ymax;
    for tick in ticks(0.0, ymax * 100.0, 5.0) {
        svg.hgrid(y_of(tick / 100.0), &format!("{}%", fmt_g(tick, false)));
    }
    svg.baseline(None);
    for i in 0..n {
        svg.vtick(x_of(i), &(i + 1).to_string(), None);
    }
    svg.add(format!(r#"<text class="tick" x="{:.1}" y="{:.1}" text-anchor="end">{}</text>"#, r, b + 34.0, esc(&tr.t("learn-axis", &[]))));
    svg.add(format!(
        r#"<rect x="{l}" y="{:.1}" width="{}" height="{:.1}" style="fill: var(--series-2)" opacity="0.12"/><text class="paneltitle" x="{}" y="{:.1}">{}</text>"#,
        y_of(NEAR),
        r - l,
        y_of(0.0) - y_of(NEAR),
        l + 6.0,
        y_of(0.0) - 5.0,
        esc(&tr.t("learn-band", &[]))
    ));
    // 組ごとの「その本数までの最速」(薄い線)
    for c in &curves {
        let pts: Vec<(f64, f64)> = c.so_far.iter().take(n).enumerate().map(|(i, v)| (x_of(i), y_of(*v))).collect();
        svg.add(path(&pts, 1, false, false, true));
    }
    // 帯(25〜75%)
    let up: Vec<(f64, f64)> = band.iter().enumerate().map(|(i, bd)| (x_of(i), y_of(bd.1))).collect();
    let dn: Vec<(f64, f64)> = band.iter().enumerate().rev().map(|(i, bd)| (x_of(i), y_of(bd.0))).collect();
    let joined: Vec<String> = up.iter().chain(dn.iter()).map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
    svg.add(format!(
        r#"<path d="M{} Z" style="fill: var(--series-1)" opacity="0.15"/>"#,
        joined.join(" L")
    ));
    let dashed: Vec<(f64, f64)> = med_each.iter().enumerate().map(|(i, v)| (x_of(i), y_of(*v))).collect();
    svg.add(path(&dashed, 1, true, false, false));
    let solid: Vec<(f64, f64)> = med.iter().enumerate().map(|(i, v)| (x_of(i), y_of(*v))).collect();
    svg.add(path(&solid, 1, false, false, false));
    for (i, ((v, e), bd)) in med.iter().zip(&med_each).zip(&band).enumerate() {
        let tip = tr.t(
            "learn-tip",
            &[
                ("v", txt(format!("{:.1}", v * 100.0))),
                ("i", int_arg((i + 1) as i64)),
                ("groups", int_arg(bd.2 as i64)),
                ("lo", txt(format!("{:.1}", bd.0 * 100.0))),
                ("hi", txt(format!("{:.1}", bd.1 * 100.0))),
                ("e", txt(format!("{:.1}", e * 100.0))),
            ],
        );
        svg.add(point(x_of(i), y_of(*v), 1, &tip, None, 4.0, false));
    }
    let labels = end_labels(
        vec![
            (y_of(med[n - 1]) + 4.0, (tr.t("learn-end-latest", &[]), "latest")),
            (y_of(med_each[n - 1]) + 4.0, (tr.t("learn-end-each", &[]), "")),
        ],
        t + 8.0,
        b,
        13.0,
    );
    for (y, (text, cls)) in labels {
        svg.add(format!(
            r#"<text class="endlabel {cls}" x="{:.1}" y="{:.1}">{text}</text>"#,
            x_of(n - 1) + 8.0,
            y
        ));
    }

    let reach = med.iter().position(|v| *v <= NEAR).map(|i| i + 1);
    let mut items: Vec<Option<Item>> = vec![Some(item(
        tr.t("learn-first", &[("v", txt(format!("{:.0}", med[0] * 100.0)))]),
        tr.t("learn-first-detail", &[("v", txt(format!("{:.1}", med[0] * 100.0))), ("groups", int_arg(band[0].2 as i64))]),
    ))];
    // 2 本目以降の、破線と太い線の差の中央値
    let gaps: Vec<f64> = med_each[1..].iter().zip(&med[1..]).map(|(e, f)| e - f).collect();
    let gap = if n > 1 { median(&gaps) } else { 0.0 };
    if gap >= 0.03 {
        items.push(Some(item(
            tr.t("learn-gap", &[("v", txt(format!("{:.0}", gap * 100.0)))]),
            tr.t("learn-gap-detail", &[]),
        )));
    }
    let head = match reach {
        Some(k) => tr.t("learn-head-reach", &[("k", int_arg(k as i64))]),
        None => tr.t("learn-head-none", &[("n", int_arg(n as i64))]),
    };
    let note = tr.t(
        "learn-note",
        &[("min", int_arg(MIN_LEARN_RUNS as i64)), ("groups", int_arg(curves.len() as i64))],
    );
    Some(Learning { svg: svg.render(), verdict: verdict(head, items, Some(note)), n: curves.len(), reach })
}
