//! 練習の優先度マップ(Python 版 insights.py の priority と _marker)。
//! 横 = 走った回数(対数)、縦 = 伸びしろ %(自己ベスト − 区間ベストの合計 ÷ 区間ベストの合計)。
//! 優先度 = 伸びしろ % ÷ √回数。点の形と色で路面を見分ける(色だけに頼らない)。

use std::cmp::Ordering;

use serde::Serialize;

use super::Combo;
use crate::charts::fmt::{esc, fmt_g, fmt_t};
use crate::charts::stats::{median, py_sum, ticks};
use crate::charts::svg::{tip_attr, Margin, Svg};
use crate::i18n::{int_arg, s as txt, Tr};
use crate::settings::Lang;
use super::{car_label, surface_label};

/// 路面ごとの形と、線の色の番号(Python の SHAPES。並びは路面の並び順)。
const SHAPES: [(&str, &str, usize); 4] =
    [("tarmac", "circle", 1), ("gravel", "square", 2), ("snow", "triangle", 3), ("unknown", "circle", 4)];

/// 優先して出す組の数。
const TOP_N: usize = 8;

/// 表に出す 1 組(Python の top の要素)。
#[derive(Serialize)]
pub struct Top {
    pub stage: String,
    pub stage_ja: Option<String>,
    pub surface: &'static str,
    pub surface_label: String,
    pub car: String,
    pub href: String,
    pub n: usize,
    pub best: f64,
    pub room: f64,
    pub pct: f64,
}

#[derive(Serialize)]
pub struct Priority {
    pub svg: String,
    pub top: Vec<Top>,
    pub n: usize,
    pub n_single: usize,
    /// (路面の名前, 形, 色の番号)
    pub legend: Vec<(String, &'static str, usize)>,
}

/// 点 1 つぶん(組の値)。
struct Pt<'a> {
    c: &'a Combo,
    n: usize,
    pct: f64,
    room: f64,
    best: f64,
    ideal: f64,
    score: f64,
    href: String,
    dx: f64,
}

/// 路面の形を 1 つ描く(Python の _marker。r は点の半径)。
fn marker(shape: &str, x: f64, y: f64, slot: usize) -> String {
    let r = 6.0;
    let st = format!(r#"class="dot" style="fill: var(--series-{slot})""#);
    match shape {
        "square" => format!(
            r#"<rect {st} x="{:.1}" y="{:.1}" width="12" height="12" rx="1"/>"#,
            x - r,
            y - r
        ),
        "triangle" => format!(
            r#"<path {st} d="M{x:.1},{:.1} L{:.1},{:.1} L{:.1},{:.1} Z"/>"#,
            y - r - 1.0,
            x + r + 1.0,
            y + r,
            x - r - 1.0,
            y + r
        ),
        _ => format!(r#"<circle {st} cx="{x:.1}" cy="{y:.1}" r="6"/>"#),
    }
}

/// 優先度マップを作る(Python の priority)。組が 3 未満なら None。stage_url は (ステージ, 車) から URL を作る。
pub fn priority(tr: Tr, combos: &[Combo], stage_url: &dyn Fn(&str, Option<&str>) -> String) -> Option<Priority> {
    let mut pts: Vec<Pt> = Vec::new();
    for c in combos {
        let comp: Vec<_> = c.runs.iter().filter(|r| r.complete).collect();
        if comp.len() < 2 || c.runs.is_empty() {
            continue;
        }
        let ideal = py_sum(
            comp[0].splits.keys().map(|k| comp.iter().map(|r| r.splits[k]).fold(f64::INFINITY, f64::min)),
        );
        let best = c.runs.iter().map(|r| r.time).fold(f64::INFINITY, f64::min);
        let room = best - ideal;
        if ideal <= 0.0 || room < -0.0005 {
            continue;
        }
        let n = c.runs.len();
        let pct = room / ideal;
        pts.push(Pt {
            c,
            n,
            pct,
            room,
            best,
            ideal,
            score: pct / (n as f64).powf(0.5),
            href: stage_url(&c.stage, Some(&c.car)),
            dx: 0.0,
        });
    }
    if pts.len() < 3 {
        return None;
    }
    let n_single = combos.iter().filter(|c| c.runs.iter().filter(|r| r.complete).count() < 2).count();

    let mut svg = Svg::new(380.0, &tr.t("prio-label", &[]), Margin { left: 56.0, right: 24.0, top: 20.0, bottom: 40.0 });
    let nmax = pts.iter().map(|p| p.n).max().unwrap_or(1);
    let lx0 = 2f64.ln() - 0.15;
    let lx1 = (nmax as f64).ln() + 0.15;
    let (l, r, t, b) = (svg.l, svg.r, svg.t, svg.b);
    let x_of = |n: f64| l + (r - l) * (n.ln() - lx0) / (lx1 - lx0);
    let pmax = pts.iter().map(|p| p.pct).fold(f64::NEG_INFINITY, f64::max) * 1.1;
    // Python の `… or 0.01`: 0 のときだけ 0.01
    let ymax = if pmax == 0.0 { 0.01 } else { pmax };
    let y_of = |v: f64| b - (b - t) * v / ymax;
    for tick in ticks(0.0, ymax * 100.0, 5.0) {
        svg.hgrid(y_of(tick / 100.0), &format!("{}%", fmt_g(tick, false)));
    }
    svg.baseline(None);
    for n in [2usize, 3, 5, 10, 20, 50, 100, 200] {
        if n <= nmax {
            svg.vtick(x_of(n as f64), &tr.t("runs-count", &[("n", int_arg(n as i64))]), None);
        }
    }
    // 目安の線(中央値)と、優先する範囲の名前
    let mn = median(&pts.iter().map(|p| p.n as f64).collect::<Vec<f64>>());
    let mp = median(&pts.iter().map(|p| p.pct).collect::<Vec<f64>>());
    svg.add(format!(
        r#"<line class="axis" stroke-dasharray="4 4" x1="{:.1}" x2="{:.1}" y1="{t}" y2="{b}"/><line class="axis" stroke-dasharray="4 4" x1="{l}" x2="{r}" y1="{:.1}" y2="{:.1}"/><text class="paneltitle" x="{}" y="{}">{}</text><text class="paneltitle" x="{}" y="{}" text-anchor="end">{}</text>"#,
        x_of(mn),
        x_of(mn),
        y_of(mp),
        y_of(mp),
        l + 6.0,
        t + 12.0,
        esc(&tr.t("prio-zone-quick", &[])),
        r - 6.0,
        b - 8.0,
        esc(&tr.t("prio-zone-done", &[]))
    ));

    // 優先度の高い順(同じなら先の並び)
    let mut ranked: Vec<usize> = (0..pts.len()).collect();
    ranked.sort_by(|&a, &b| pts[b].score.partial_cmp(&pts[a].score).unwrap_or(Ordering::Equal));
    // 同じ回数の点が縦一列に重なるので、回数ごとに少しずつ左右にずらす
    let mut by_pct: Vec<usize> = (0..pts.len()).collect();
    by_pct.sort_by(|&a, &b| pts[a].pct.partial_cmp(&pts[b].pct).unwrap_or(Ordering::Equal));
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for &i in &by_pct {
        match groups.iter_mut().find(|(n, _)| *n == pts[i].n) {
            Some((_, g)) => g.push(i),
            None => groups.push((pts[i].n, vec![i])),
        }
    }
    for (_, group) in &groups {
        for (k, &i) in group.iter().enumerate() {
            pts[i].dx = if group.len() > 2 { ((k % 3) as f64 - 1.0) * 6.0 } else { 0.0 };
        }
    }
    // 優先度の高い点を上に重ねる(低い順に描く)
    let mut draw_order: Vec<usize> = (0..pts.len()).collect();
    draw_order.sort_by(|&a, &b| pts[a].score.partial_cmp(&pts[b].score).unwrap_or(Ordering::Equal));
    for &i in &draw_order {
        let p = &pts[i];
        let (shape, slot) = shape_of(p.c.surface);
        let x = x_of(p.n as f64) + p.dx;
        let y = y_of(p.pct);
        // 日本語の名前は日本語の画面だけに出す(英語の画面は、英語の名前だけ)
        let paren = match p.c.stage_ja.as_deref().filter(|s| !s.is_empty() && tr.lang() == Lang::Ja) {
            Some(ja) => format!("({ja})"),
            None => String::new(),
        };
        let runs = tr.t("prio-runs", &[("n", int_arg(p.n as i64))]);
        let tip = format!(
            "{}{paren}\n{}\n{}\n{}",
            p.c.stage,
            tr.t("prio-carline", &[("car", txt(car_label(tr, &p.c.car))), ("surface", txt(surface_label(tr, p.c.surface)))]),
            tr.t("prio-line3", &[("runs", txt(runs)), ("best", txt(fmt_t(p.best, false)))]),
            tr.t(
                "prio-ideal",
                &[
                    ("ideal", txt(fmt_t(p.ideal, false))),
                    ("room", txt(format!("{:.1}", p.room))),
                    ("pct", txt(format!("{:.1}", p.pct * 100.0))),
                ],
            )
        );
        svg.add(format!(
            r#"<g><circle class="hit" cx="{x:.1}" cy="{y:.1}" r="11" {} data-href="{}"/>{}</g>"#,
            tip_attr(&tip),
            esc(&p.href),
            marker(shape, x, y, slot)
        ));
    }
    // 上位 5 つは名前を直接書く
    let top_idx: Vec<usize> = ranked.iter().copied().take(TOP_N).collect();
    for (rank, &i) in top_idx.iter().take(5).enumerate() {
        let p = &pts[i];
        let x = x_of(p.n as f64) + p.dx;
        let y = y_of(p.pct);
        let (anchor, dx) = if x < (l + r) / 2.0 { ("start", 10.0) } else { ("end", -10.0) };
        svg.add(format!(
            r#"<text class="endlabel latest" x="{:.1}" y="{:.1}" text-anchor="{anchor}" pointer-events="none">{}. {}</text>"#,
            x + dx,
            y + 4.0,
            rank + 1,
            esc(&p.c.stage)
        ));
    }
    let legend = SHAPES
        .iter()
        .filter(|(id, _, _)| pts.iter().any(|p| p.c.surface == *id))
        .map(|(id, shape, slot)| (surface_label(tr, id), *shape, *slot))
        .collect();
    let top = top_idx
        .iter()
        .map(|&i| {
            let p = &pts[i];
            Top {
                stage: p.c.stage.clone(),
                stage_ja: p.c.stage_ja.clone(),
                surface: p.c.surface,
                surface_label: surface_label(tr, p.c.surface),
                car: car_label(tr, &p.c.car),
                href: p.href.clone(),
                n: p.n,
                best: p.best,
                room: p.room,
                pct: p.pct,
            }
        })
        .collect();
    Some(Priority { svg: svg.render(), top, n: pts.len(), n_single, legend })
}

/// 路面の形と色の番号(SHAPES にない路面は、不明と同じ)。
fn shape_of(surface: &str) -> (&'static str, usize) {
    SHAPES.iter().find(|(name, _, _)| *name == surface).map(|(_, shape, slot)| (*shape, *slot)).unwrap_or(("circle", 4))
}
