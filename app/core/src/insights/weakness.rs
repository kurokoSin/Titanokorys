//! 弱点の傾向(Python 版 insights.py の weakness・_weak_result・_compare・_surface_item・weakness_svg・weakness_verdict)。
//! 区間の種類ごとに「長さの割にどれだけタイムを失っているか」(1.0 = 長さ相応)を出す。組ごとに割合にしてから足す。

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::{
    Combo, BOOT, CLEAR_WEAK, DENSE, MIN_CAT_SECTIONS, MIN_CAT_STAGES, MIN_SURFACE_COMBOS, MIN_WEAK_RUNS, SURFACES, WEAK_RATIO,
};
use crate::charts::course::{corners, course_km, fast_zones, hazard_name, hazard_todo, hazards, marks, section_bounds, Hazard, HARD, HAZARDS, MARKS};
use crate::charts::fmt::{esc, fmt_g};
use crate::charts::runs::Run;
use crate::charts::stats::{median, py_sum, quantile, ticks};
use crate::charts::svg::{tip_attr, Margin, Svg};
use crate::charts::verdict::{item, verdict, Item, Verdict};
use crate::i18n::{int_arg, s as txt, Tr};
use super::surface_label;
use crate::pyrandom::PyRandom;

/// 区間の種類(キー・名前・見直すこと)。1 つの区間がいくつもの種類に入る(Python の CATS)。
pub struct Cat {
    pub key: &'static str,
    pub name: String,
    pub todo: String,
}

/// 区間の種類の一覧(言語に合わせた名前と見直すこと)。
pub fn cats(tr: Tr) -> Vec<Cat> {
    let mut out = vec![
        Cat { key: "start", name: tr.t("cat-start", &[]), todo: tr.t("cat-start-todo", &[]) },
        Cat { key: "fast", name: tr.t("cat-fast", &[]), todo: tr.t("kind-todo-fast", &[]) },
        Cat { key: "dense", name: tr.t("cat-dense", &[]), todo: tr.t("kind-todo-corners", &[]) },
    ];
    for (kind, ..) in HAZARDS.iter().chain(MARKS.iter()) {
        let name = tr.t("cat-many", &[("name", txt(hazard_name(tr, kind)))]);
        out.push(Cat { key: kind, name, todo: hazard_todo(tr, kind) });
    }
    out
}

/// 区間の 1 つの手がかり(Python の集合の要素)。"start" や "fast" は文字、(種類, 密度) は組の中で数える要素。
#[derive(Clone, Debug, PartialEq)]
pub enum Feature {
    Plain(&'static str),
    Share(&'static str, f64),
}

/// 区間の手がかり(密度の組)を、コースの読み取り(コーナー・注意する要素・高速区間)から作る(Python の section_features)。
/// med は区間の番号の順に並べた区間タイムの中央値。
pub fn section_features(combo: &Combo, med: &[(i64, f64)]) -> Vec<(i64, Vec<Feature>)> {
    let mut feats: Vec<(i64, Vec<Feature>)> = med.iter().map(|(k, _)| (*k, Vec::new())).collect();
    if let Some(first) = feats.first_mut() {
        first.1.push(Feature::Plain("start"));
    }
    if combo.notes.is_empty() {
        return feats;
    }
    let cs = corners(&combo.notes);
    let mut hz: Vec<Hazard> = hazards(&combo.notes);
    hz.extend(marks(&combo.notes));
    let total = course_km(&combo.notes, combo.length_km);
    let zones = fast_zones(&cs, total);
    let hard: Vec<f64> = cs.iter().filter(|c| c.angle >= HARD).map(|c| c.km).collect();
    for (k, (a, b)) in section_bounds(med, total) {
        let span = (b - a).max(1e-9);
        let fast = py_sum(zones.iter().map(|(z0, z1)| 0f64.max(b.min(*z1) - a.max(*z0)))) / span;
        let entry = &mut feats.iter_mut().find(|(n, _)| *n == k).expect("区間がある").1;
        if fast >= 0.6 {
            entry.push(Feature::Plain("fast"));
        }
        // 密度(1 km あたりの数)は、全区間の平均と比べてから種類に直す(weakness の中)
        let dense = hard.iter().filter(|km| a <= **km && **km < b).count();
        entry.push(Feature::Share("dense", dense as f64 / span));
        // charts.hazard_counts と同じ数え方(種類ごとに数える)
        let mut counts: Vec<(&'static str, usize)> = Vec::new();
        for h in hz.iter().filter(|h| a <= h.km && h.km < b) {
            match counts.iter_mut().find(|(kind, _)| *kind == h.kind) {
                Some(c) => c.1 += 1,
                None => counts.push((h.kind, 1)),
            }
        }
        for (kind, n) in counts {
            entry.push(Feature::Share(kind, n as f64 / span));
        }
    }
    feats
}

/// 区間 1 つの、種類の集合(分類後)と、失ったタイムの割合・かかる時間の割合。
#[derive(Clone)]
pub struct Sec {
    pub keys: Vec<&'static str>,
    pub loss: f64,
    pub time: f64,
}

/// 組 1 つぶんの区間(分類後)。
pub struct ComboSecs {
    pub stage: String,
    pub surface: &'static str,
    pub complete: usize,
    pub secs: Vec<Sec>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Row {
    pub key: &'static str,
    pub name: String,
    pub todo: String,
    pub ratio: f64,
    pub lo: f64,
    pub hi: f64,
    pub n: usize,
    pub stages: usize,
    pub enough: bool,
    pub loss_share: f64,
    pub time_share: f64,
}

#[derive(Serialize)]
pub struct WeakResult {
    #[serde(skip)]
    pub rows: Vec<Row>,
    pub n_combos: usize,
    pub n_runs: usize,
    pub svg: String,
    pub verdict: Verdict,
}

#[derive(Serialize)]
pub struct SurfaceResult {
    pub name: &'static str,
    /// 路面の名前(表示用。言語に合わせる)
    pub label: String,
    pub n_combos: usize,
    pub result: Option<WeakResult>,
}

/// 比較表の 1 マス(路面ごとの 1 つの種類)。
#[derive(Serialize)]
pub struct Cell {
    pub ratio: f64,
    pub lo: f64,
    pub hi: f64,
    pub n: usize,
    pub stages: usize,
    pub enough: bool,
    pub weak: bool,
    pub strong: bool,
}

#[derive(Serialize)]
pub struct CmpRow {
    pub key: &'static str,
    pub name: String,
    pub cells: Vec<Option<Cell>>,
}

#[derive(Serialize)]
pub struct Compare {
    /// (列の名前, 組の数)
    pub cols: Vec<(String, usize)>,
    pub rows: Vec<CmpRow>,
}

#[derive(Serialize)]
pub struct Weakness {
    pub n_combos: usize,
    pub n_runs: usize,
    #[serde(skip)]
    pub rows: Vec<Row>,
    pub svg: String,
    pub verdict: Verdict,
    pub surfaces: Vec<SurfaceResult>,
    pub compare: Compare,
}

/// 組 1 つの、区間ごとの手がかりを読む前の値。
struct RawCombo<'a> {
    combo: &'a Combo,
    complete: usize,
    /// (区間の番号, 手がかり, 失った割合, かかる時間の割合)
    secs: Vec<(i64, Vec<Feature>, f64, f64)>,
}

/// 弱点の傾向を出す(Python の weakness)。全体と路面ごと。使える組が 3 未満なら None。
pub fn weakness(tr: Tr, combos: &[Combo]) -> Option<Weakness> {
    let mut raw: Vec<RawCombo> = Vec::new();
    for c in combos {
        let comp: Vec<&Run> = c.runs.iter().filter(|r| r.complete).collect();
        if comp.len() < MIN_WEAK_RUNS {
            continue;
        }
        let ns: Vec<i64> = comp[0].splits.keys().copied().collect();
        let best: Vec<f64> = ns.iter().map(|k| comp.iter().map(|r| r.splits[k]).fold(f64::INFINITY, f64::min)).collect();
        let med: Vec<(i64, f64)> = ns
            .iter()
            .map(|&k| (k, median(&comp.iter().map(|r| r.splits[&k]).collect::<Vec<f64>>())))
            .collect();
        let loss: Vec<f64> = ns
            .iter()
            .zip(&best)
            .map(|(k, b)| py_sum(comp.iter().map(|r| r.splits[k] - b)))
            .collect();
        let tl = py_sum(loss.iter().copied());
        let tt = py_sum(med.iter().map(|(_, x)| *x));
        if tl <= 0.0 || tt <= 0.0 {
            continue;
        }
        let feats = section_features(c, &med);
        let secs = feats
            .into_iter()
            .enumerate()
            .map(|(i, (k, f))| (k, f, loss[i] / tl, med[i].1 / tt))
            .collect();
        raw.push(RawCombo { combo: c, complete: comp.len(), secs });
    }
    if raw.len() < 3 {
        return None;
    }
    // 「◯が多い区間」= その要素の密度が、全区間(コース・路面をまたいで)の平均の DENSE 倍以上
    let total_secs: usize = raw.iter().map(|r| r.secs.len()).sum();
    let mut avg: HashMap<&'static str, f64> = HashMap::new();
    for r in &raw {
        for (_, f, _, _) in &r.secs {
            for x in f {
                if let Feature::Share(kind, d) = x {
                    *avg.entry(kind).or_insert(0.0) += d / total_secs as f64;
                }
            }
        }
    }
    let per_combo: Vec<ComboSecs> = raw
        .iter()
        .map(|r| ComboSecs {
            stage: r.combo.stage.clone(),
            surface: r.combo.surface,
            complete: r.complete,
            secs: r
                .secs
                .iter()
                .map(|(_, f, loss, time)| Sec { keys: classify(f, &avg), loss: *loss, time: *time })
                .collect(),
        })
        .collect();

    let all: Vec<&ComboSecs> = per_combo.iter().collect();
    let overall = weak_result(tr, &all, None);
    let mut surfaces = Vec::new();
    for sf in SURFACES {
        let sub: Vec<&ComboSecs> = per_combo.iter().filter(|c| c.surface == sf).collect();
        let result = (sub.len() >= MIN_SURFACE_COMBOS).then(|| weak_result(tr, &sub, Some(sf)));
        surfaces.push(SurfaceResult { name: sf, label: surface_label(tr, sf), n_combos: sub.len(), result });
    }
    let compare = compare(tr, &overall, &surfaces);
    let mut verdict = overall.verdict.clone();
    if let Some(it) = surface_item(tr, &overall.rows, &surfaces) {
        verdict.items.push(it);
        verdict.items.truncate(3);
    }
    Some(Weakness {
        n_combos: overall.n_combos,
        n_runs: overall.n_runs,
        rows: overall.rows.clone(),
        svg: overall.svg.clone(),
        verdict,
        surfaces,
        compare,
    })
}

/// 手がかりを、今の集合(分類後の種類)に直す(Python の cls)。密度は全区間の平均の DENSE 倍以上で「多い」。
fn classify(f: &[Feature], avg: &HashMap<&'static str, f64>) -> Vec<&'static str> {
    f.iter()
        .filter_map(|x| match x {
            Feature::Plain(k) => Some(*k),
            Feature::Share(k, d) => avg.get(k).filter(|a| **a != 0.0 && *d >= **a * DENSE).map(|_| *k),
        })
        .collect()
}

/// 組の一覧(区間の種類は決定済み)から、種類ごとの倍率と 80% の幅・グラフ・ひとことを作る(Python の _weak_result)。
fn weak_result(tr: Tr, per: &[&ComboSecs], surface: Option<&str>) -> WeakResult {
    let n = per.len();
    // 幅は、組を選び直した同じ BOOT 組の標本を全種類で使い回す(標本は 1 回だけ作る)
    let mut rng = PyRandom::new(0);
    let mut samples: Vec<Vec<usize>> = Vec::with_capacity(BOOT);
    for _ in 0..BOOT {
        let mut idx = Vec::with_capacity(n);
        for _ in 0..n {
            idx.push(rng.randrange(n));
        }
        samples.push(idx);
    }
    let mut rows: Vec<Row> = Vec::new();
    for cat in cats(tr) {
        let key = cat.key;
        let hits: Vec<(&ComboSecs, &Sec)> = per
            .iter()
            .flat_map(|c| c.secs.iter().filter(move |s| s.keys.contains(&key)).map(move |s| (*c, s)))
            .collect();
        if hits.is_empty() {
            continue;
        }
        let ls: Vec<f64> = per.iter().map(|c| py_sum(c.secs.iter().filter(|s| s.keys.contains(&key)).map(|s| s.loss))).collect();
        let ts: Vec<f64> = per.iter().map(|c| py_sum(c.secs.iter().filter(|s| s.keys.contains(&key)).map(|s| s.time))).collect();
        let r = py_sum(ls.iter().copied()) / py_sum(ts.iter().copied());
        let mut boot: Vec<f64> = Vec::new();
        for idx in &samples {
            let t = py_sum(idx.iter().map(|&i| ts[i]));
            if t != 0.0 {
                boot.push(py_sum(idx.iter().map(|&i| ls[i])) / t);
            }
        }
        let (lo, hi) = if boot.is_empty() { (r, r) } else { (quantile(&boot, 0.1), quantile(&boot, 0.9)) };
        let stages: HashSet<&str> = hits.iter().map(|(c, _)| c.stage.as_str()).collect();
        let enough = hits.len() >= MIN_CAT_SECTIONS && stages.len() >= MIN_CAT_STAGES;
        rows.push(Row {
            key,
            name: cat.name,
            todo: cat.todo,
            ratio: r,
            lo,
            hi,
            n: hits.len(),
            stages: stages.len(),
            enough,
            loss_share: py_sum(hits.iter().map(|(_, s)| s.loss)) / n as f64,
            time_share: py_sum(hits.iter().map(|(_, s)| s.time)) / n as f64,
        });
    }
    // 使える種類を先に、倍率の大きい順(同じなら先の並び。Python の sort と同じ)
    rows.sort_by(|a, b| (!a.enough).cmp(&!b.enough).then(b.ratio.partial_cmp(&a.ratio).unwrap_or(Ordering::Equal)));
    let svg = weakness_svg(tr, &rows);
    let verdict = weakness_verdict(tr, &rows, n, surface);
    WeakResult {
        rows,
        n_combos: n,
        n_runs: per.iter().map(|c| c.complete).sum(),
        svg,
        verdict,
    }
}

/// 比較表: 行 = 区間の種類(全体の並び順)、列 = 全体と各路面(Python の _compare)。
fn compare(tr: Tr, overall: &WeakResult, surfaces: &[SurfaceResult]) -> Compare {
    // 列: 全体と各路面(結果が無い路面は空)
    let mut cols: Vec<Option<&WeakResult>> = vec![Some(overall)];
    cols.extend(surfaces.iter().map(|s| s.result.as_ref()));
    let by: Vec<HashMap<&str, &Row>> = cols
        .iter()
        .map(|res| res.map(|r| r.rows.iter().map(|x| (x.key, x)).collect()).unwrap_or_default())
        .collect();
    let rows = overall
        .rows
        .iter()
        .map(|r| CmpRow {
            key: r.key,
            name: r.name.clone(),
            cells: by
                .iter()
                .map(|m| {
                    m.get(r.key).map(|x| Cell {
                        ratio: x.ratio,
                        lo: x.lo,
                        hi: x.hi,
                        n: x.n,
                        stages: x.stages,
                        enough: x.enough,
                        weak: is_weak(x),
                        strong: is_strong(x) && x.key != "start",
                    })
                })
                .collect(),
        })
        .collect();
    // 列の見出しの下の数: 全体の組の数、路面は結果が無くてもその路面の組の数
    let mut col_counts = vec![(tr.t("insight-overall", &[]), overall.n_combos)];
    col_counts.extend(surfaces.iter().map(|s| (s.label.clone(), s.n_combos)));
    Compare { cols: col_counts, rows }
}

/// 全体の弱点が、特定の路面でだけ出ているなら一言添える(Python の _surface_item)。
fn surface_item(tr: Tr, overall: &[Row], surfaces: &[SurfaceResult]) -> Option<Item> {
    for r in overall.iter().filter(|r| is_weak(r)) {
        let mut weak_in: Vec<String> = Vec::new();
        let mut ok_in: Vec<String> = Vec::new();
        let mut det: Vec<String> = Vec::new();
        for s in surfaces {
            let Some(x) = s.result.as_ref().and_then(|res| res.rows.iter().find(|x| x.key == r.key)) else { continue };
            if !x.enough {
                continue;
            }
            let label = s.label.clone();
            det.push(tr.t("weak-surface-det", &[("s", txt(&label)), ("v", txt(ratio_text(tr, x.ratio)))]));
            if x.ratio >= 1.05 {
                weak_in.push(label);
            } else if x.ratio < 1.0 + (WEAK_RATIO - 1.0) / 2.0 {
                ok_in.push(label);
            }
        }
        if !weak_in.is_empty() && !ok_in.is_empty() {
            // 区間の名前の短い形(「〜が多い区間」を外した名前)
            let short = match r.key {
                "start" | "fast" => r.name.clone(),
                "dense" => tr.t("cat-dense-short", &[]),
                kind => hazard_name(tr, kind),
            };
            let sep = tr.t("list-sep", &[]);
            return Some(item(
                tr.t(
                    "weak-surface-item",
                    &[
                        ("short", txt(short)),
                        ("weak", txt(weak_in.join(&sep))),
                        ("ok", txt(ok_in.join(&sep))),
                    ],
                ),
                det.join(&sep),
            ));
        }
    }
    None
}

/// 横棒(1.0 から左右に伸びる)。線は 80% の幅。数が少ない種類は灰色にする(Python の weakness_svg)。
fn weakness_svg(tr: Tr, rows: &[Row]) -> String {
    let row_h = 30.0;
    let mut svg = Svg::new(
        40.0 + row_h * rows.len() as f64 + 30.0,
        &tr.t("weak-axis", &[]),
        Margin { left: 250.0, right: 60.0, top: 24.0, bottom: 30.0 },
    );
    let vals: Vec<f64> = rows.iter().flat_map(|r| [r.lo, r.hi, r.ratio]).collect();
    let vmin = vals.iter().copied().fold(f64::INFINITY, f64::min);
    let vmax = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let lo = 0.5f64.min(vmin - 0.05);
    let hi = 1.5f64.max(vmax + 0.05);
    let (l, r) = (svg.l, svg.r);
    let x_of = |v: f64| l + (r - l) * (v - lo) / (hi - lo);
    for t in ticks(lo, hi, 6.0) {
        let x = x_of(t);
        svg.add(format!(
            r#"<line class="gridline" x1="{x:.1}" x2="{x:.1}" y1="{t_}" y2="{b}"/>"#,
            t_ = svg.t,
            b = svg.b
        ));
        svg.vtick(x, &ratio_tick(tr, t), None);
    }
    let x1 = x_of(1.0);
    svg.add(format!(
        r#"<line class="axis" x1="{x1:.1}" x2="{x1:.1}" y1="{y1}" y2="{b}" stroke-width="2"/><text class="tick" x="{x1:.1}" y="{ty}" text-anchor="middle">{even}</text>"#,
        y1 = svg.t - 8.0,
        b = svg.b,
        ty = svg.t - 12.0,
        even = esc(&tr.t("weak-even", &[]))
    ));
    for (i, r) in rows.iter().enumerate() {
        let yc = svg.t + row_h * i as f64 + row_h / 2.0;
        let weak = is_weak(r);
        let strong = is_strong(r) && r.key != "start";
        let slot = if weak { 2 } else { 1 };
        let cls = if r.enough { "" } else { r#" opacity="0.45""# };
        let label = format!("{}{}", r.name, if r.enough { String::new() } else { tr.t("weak-few-tag", &[]) });
        svg.add(format!(
            r#"<text class="rowlabel" x="{x}" y="{y:.1}" text-anchor="end"{cls}>{t}</text>"#,
            x = svg.l - 10.0,
            y = yc + 4.0,
            t = esc(&label)
        ));
        let (xa, xb) = {
            let (a, b) = (x1, x_of(r.ratio));
            (a.min(b), a.max(b))
        };
        let fill = if r.enough { format!("var(--series-{slot})") } else { "var(--text-secondary)".to_string() };
        svg.add(format!(
            r#"<rect x="{xa:.1}" y="{y:.1}" width="{w:.1}" height="16" rx="3" style="fill: {fill}"{cls}/>"#,
            y = yc - 8.0,
            w = (xb - xa).max(1.0)
        ));
        svg.add(format!(
            r#"<line x1="{a:.1}" x2="{b:.1}" y1="{yc:.1}" y2="{yc:.1}" style="stroke: var(--text-primary)" stroke-width="1.5"{cls}/>"#,
            a = x_of(r.lo),
            b = x_of(r.hi)
        ));
        let tag = if weak {
            tr.t("weak-tag-weak", &[])
        } else if strong {
            tr.t("weak-tag-strong", &[])
        } else {
            String::new()
        };
        if !tag.is_empty() {
            svg.add(format!(
                r#"<text class="val" x="{x:.1}" y="{y:.1}" font-weight="700">{tag}</text>"#,
                x = x_of(r.hi.max(r.ratio).max(1.0)) + 6.0,
                y = yc + 4.0
            ));
        }
        let tip = tr.t(
            "weak-tip",
            &[
                ("ratio", txt(format!("{:.2}", r.ratio))),
                ("lo", txt(format!("{:.2}", r.lo))),
                ("hi", txt(format!("{:.2}", r.hi))),
                ("name", txt(&r.name)),
                ("n", int_arg(r.n as i64)),
                ("stages", int_arg(r.stages as i64)),
                ("time", txt(format!("{:.0}", r.time_share * 100.0))),
                ("loss", txt(format!("{:.0}", r.loss_share * 100.0))),
            ],
        );
        svg.add(format!(
            r#"<rect class="hit" x="{x}" y="{y:.1}" width="{w}" height="{row_h}" {tip}/>"#,
            x = svg.l - 240.0,
            y = yc - row_h / 2.0,
            w = svg.r - svg.l + 240.0,
            tip = tip_attr(&tip)
        ));
    }
    svg.render()
}

pub fn is_weak(r: &Row) -> bool {
    r.enough && r.lo > CLEAR_WEAK && r.ratio >= WEAK_RATIO
}

pub fn is_strong(r: &Row) -> bool {
    r.enough && r.hi < 1.0 && r.ratio <= 1.0 / WEAK_RATIO
}

/// 一言(Python の weakness_verdict)。
fn weakness_verdict(tr: Tr, rows: &[Row], n_combos: usize, surface: Option<&str>) -> Verdict {
    let ok: Vec<&Row> = rows.iter().filter(|r| r.enough).collect();
    let weak: Vec<&Row> = ok.iter().copied().filter(|r| is_weak(r)).collect();
    // 最初の区間はスタートの蹴り出し(誰でもほぼ同じ時間)を含むので、失いにくくて当然。得意とは言わない
    let strong: Vec<&Row> = ok.iter().copied().filter(|r| is_strong(r) && r.key != "start").collect();
    let det = |r: &Row| {
        tr.t(
            "weak-det",
            &[
                ("ratio", txt(format!("{:.2}", r.ratio))),
                ("lo", txt(format!("{:.2}", r.lo))),
                ("hi", txt(format!("{:.2}", r.hi))),
                ("n", int_arg(r.n as i64)),
                ("stages", int_arg(r.stages as i64)),
            ],
        )
    };
    let mut items: Vec<Option<Item>> = Vec::new();
    let mut head: String;
    if let Some(first) = weak.first() {
        head = tr.t("weak-head", &[("name", txt(&first.name))]);
        for r in weak.iter().take(2) {
            items.push(Some(item(tr.t("weak-item", &[("name", txt(&r.name)), ("todo", txt(&r.todo))]), det(r))));
        }
    } else {
        let top = ok.iter().copied().find(|r| r.key != "start");
        head = if top.is_some() { tr.t("weak-none", &[]) } else { tr.t("weak-few-sections", &[]) };
        if let Some(top) = top.filter(|t| t.ratio > 1.0) {
            let why = if top.lo > CLEAR_WEAK { tr.t("weak-why-small", &[]) } else { tr.t("weak-why-cross", &[]) };
            items.push(Some(item(tr.t("weak-maybe", &[("name", txt(&top.name)), ("why", txt(why))]), det(top))));
        }
    }
    if let Some(s) = strong.first() {
        items.push(Some(item(tr.t("weak-strong", &[("name", txt(&s.name))]), det(s))));
    }
    let sf_label = surface.map(|sf| surface_label(tr, sf));
    if let Some(sf) = &sf_label {
        head = tr.t("weak-surface-head", &[("sf", txt(sf)), ("head", txt(head))]);
    }
    let note = match &sf_label {
        Some(sf) => tr.t("weak-note-surface", &[("s", txt(sf)), ("n", int_arg(n_combos as i64))]),
        None => tr.t("weak-note", &[("n", int_arg(n_combos as i64))]),
    };
    verdict(head, items.into_iter().take(3).collect(), Some(note))
}

/// 倍率の表示(小数 2 桁。「1.20 倍」)。
fn ratio_text(tr: Tr, v: f64) -> String {
    tr.t("weak-ratio", &[("v", txt(format!("{v:.2}")))])
}

/// 軸の目盛り(Python の {:g} の書き方。「0.5 倍」「1 倍」)。
fn ratio_tick(tr: Tr, v: f64) -> String {
    tr.t("weak-ratio", &[("v", txt(fmt_g(v, false)))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_follow_the_python_order() {
        let c = cats(Tr(crate::settings::Lang::Ja));
        assert_eq!(c[0].key, "start");
        assert_eq!(c[1].key, "fast");
        assert_eq!(c[2].key, "dense");
        assert_eq!(c.len(), 3 + HAZARDS.len() + MARKS.len());
        assert_eq!(c.last().map(|x| x.name.as_str()), Some("緩いカーブ(5・6・sl・flt)が多い区間"));
        assert_eq!(c[3].name, "直角が多い区間");
        assert_eq!(cats(Tr(crate::settings::Lang::En))[3].name, "Section with many right angles");
    }

    #[test]
    fn weak_and_strong_need_enough_sections() {
        let base = Row {
            key: "sq",
            name: "直角が多い区間".into(),
            todo: String::new(),
            ratio: 1.2,
            lo: 1.15,
            hi: 1.3,
            n: 9,
            stages: 3,
            enough: true,
            loss_share: 0.0,
            time_share: 0.0,
        };
        assert!(is_weak(&base));
        assert!(!is_weak(&Row { enough: false, ..base.clone() }));
        assert!(!is_weak(&Row { lo: 0.95, ..base.clone() }));
        let strong = Row { ratio: 0.8, lo: 0.7, hi: 0.9, ..base };
        assert!(is_strong(&strong));
    }
}
