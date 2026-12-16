//! 条件別(Python 版 charts.py の condition_charts と verdict_conditions)。
//! 天候・モード・TCS・ABS ごとにタイムを並べる(点 = 1 走、太い縦線 = 中央値)。2 グループ以上あるものだけ。

use serde::Serialize;

use super::fmt::{esc, fmt_t, when};
use super::runs::Run;
use super::stats::{median, quantile, ticks};
use super::svg::{tip_attr, Margin, Svg};
use super::verdict::{item, verdict, Item, Verdict};
use crate::i18n::{int_arg, s as txt, Tr};

/// 1 つの条件(Dry など)を比べるのに要る回数。
pub const MIN_GROUP: usize = 3;

/// 条件の項目: (内部の番号、走行からその値を取り出す)。値が無ければ比べない。
type Dim = (&'static str, fn(&Run) -> Option<String>);

/// 条件の項目の名前(言語に合わせて)。
fn dim_label(tr: Tr, id: &str) -> String {
    tr.t(&format!("dim-{id}"), &[])
}

fn on_off(v: Option<i64>) -> Option<String> {
    match v {
        Some(1) => Some("ON".to_string()),
        Some(0) => Some("OFF".to_string()),
        _ => None,
    }
}

pub const DIMS: [Dim; 4] = [
    ("weather", |r| r.weather.clone()),
    ("mode", |r| r.mode.clone()),
    ("tcs", |r| on_off(r.tcs)),
    ("abs", |r| on_off(r.abs)),
];

/// 条件の 1 グループの数字(表示用)。
#[derive(Serialize, Clone)]
pub struct CondRow {
    pub group: String,
    pub n: usize,
    pub median: f64,
    pub best: f64,
}

#[derive(Serialize)]
pub struct ConditionChart {
    pub name: String,
    pub svg: String,
    pub rows: Vec<CondRow>,
}

/// 天候・モード・TCS・ABS ごとのタイム。2 グループ以上ある項目だけ(走行が 3 回未満なら出さない)。
pub fn condition_charts(tr: Tr, runs: &[Run], run_url: &dyn Fn(i64) -> String) -> Vec<ConditionChart> {
    if runs.len() < 3 {
        return Vec::new();
    }
    let mut t_all: Vec<f64> = runs.iter().map(|r| r.time).collect();
    t_all.sort_by(|a, b| a.total_cmp(b));
    let lo0 = t_all[0];
    let hi0 = if t_all.len() >= 10 { quantile(&t_all, 0.95) } else { t_all[t_all.len() - 1] };
    let pad = ((hi0 - lo0) * 0.05).max(0.5);
    let (lo, hi) = (lo0 - pad, hi0 + pad);
    let mut out = Vec::new();
    for (id, key) in DIMS {
        let name = dim_label(tr, id);
        // 値ごとに、最初に出てきた順で集める
        let mut groups: Vec<(String, Vec<&Run>)> = Vec::new();
        for r in runs {
            let Some(v) = key(r).filter(|v| !v.is_empty()) else { continue };
            match groups.iter_mut().find(|(g, _)| *g == v) {
                Some((_, rs)) => rs.push(r),
                None => groups.push((v, vec![r])),
            }
        }
        if groups.len() < 2 {
            continue;
        }
        // 中央値の速い順(同じなら先に出た順)
        groups.sort_by(|a, b| {
            let ma = median(&a.1.iter().map(|r| r.time).collect::<Vec<_>>());
            let mb = median(&b.1.iter().map(|r| r.time).collect::<Vec<_>>());
            ma.total_cmp(&mb)
        });
        let h = 40.0 + 44.0 * groups.len() as f64;
        let mut svg = Svg::new(h, &tr.t("cond-chart-label", &[("name", txt(&name))]), Margin { left: 110.0, right: 16.0, top: 8.0, bottom: 28.0 });
        let (sl, sr, st, sb) = (svg.l, svg.r, svg.t, svg.b);
        let x = |v: f64| sl + (sr - sl) * (v.max(lo).min(hi) - lo) / (hi - lo);
        for t in ticks(lo, hi, 6.0) {
            let xx = x(t);
            svg.add(format!(r#"<line class="gridline" x1="{xx:.1}" x2="{xx:.1}" y1="{st}" y2="{sb}"/>"#));
            let full = fmt_t(t, false);
            let label = if full.ends_with(".000") { fmt_t(t, true) } else { full[..full.len() - 2].to_string() };
            svg.vtick(xx, &label, None);
        }
        let mut rows = Vec::new();
        for (i, (g, rs)) in groups.iter().enumerate() {
            let cy = st + 22.0 + i as f64 * 44.0;
            let times: Vec<f64> = rs.iter().map(|r| r.time).collect();
            let med = median(&times);
            let best = times.iter().copied().fold(f64::INFINITY, f64::min);
            rows.push(CondRow { group: g.clone(), n: rs.len(), median: med, best });
            svg.add(format!(
                r#"<text class="tick" x="{}" y="{}" text-anchor="end" style="fill: var(--text-primary); font-weight:600">{}</text><text class="tick" x="{}" y="{}" text-anchor="end">{}</text>"#,
                sl - 8.0,
                cy - 2.0,
                esc(g),
                sl - 8.0,
                cy + 12.0,
                esc(&tr.t("runs-count", &[("n", int_arg(rs.len() as i64))]))
            ));
            for (j, r) in rs.iter().enumerate() {
                // 重なりを少しずらす(決まった並び)
                let jitter = ((j * 37) % 11) as f64 - 5.0;
                let jitter = jitter * 1.6;
                let over = if r.time > hi { tr.t("cond-over", &[]) } else { String::new() };
                let tip = tr.t(
                    "cond-tip",
                    &[
                        ("g", txt(g)),
                        ("n", int_arg(r.n)),
                        ("when", txt(when(tr, &r.taken_at))),
                        ("time", txt(fmt_t(r.time, false))),
                        ("over", txt(over)),
                    ],
                );
                svg.add(format!(
                    r#"<g><circle class="hit" cx="{:.1}" cy="{:.1}" r="8" {} data-href="{}"/><circle cx="{:.1}" cy="{:.1}" r="4" style="fill: var(--series-1)" fill-opacity="0.55" pointer-events="none"/></g>"#,
                    x(r.time),
                    cy + jitter,
                    tip_attr(&tip),
                    esc(&run_url(r.id)),
                    x(r.time),
                    cy + jitter
                ));
            }
            svg.add(format!(
                r#"<line x1="{:.1}" x2="{:.1}" y1="{}" y2="{}" stroke="var(--text-primary)" stroke-width="3" stroke-linecap="round"/>"#,
                x(med),
                x(med),
                cy - 14.0,
                cy + 14.0
            ));
        }
        out.push(ConditionChart { name: name.to_string(), svg: svg.render(), rows });
    }
    out
}

/// 条件別の総評: 各条件が MIN_GROUP 回以上ある条件どうしだけ比べる。1 種類しか走っていない条件は比べられないと言う。
pub fn verdict_conditions(tr: Tr, runs: &[Run], conds: &[ConditionChart]) -> Option<Verdict> {
    if runs.is_empty() {
        return None;
    }
    // (差, 行) と、回数が足りない行(待ち)と、1 種類だけの条件
    let mut diffs: Vec<(f64, Item)> = Vec::new();
    let mut waits: Vec<Item> = Vec::new();
    let mut only: Vec<String> = Vec::new();
    for (id, key) in DIMS {
        let nm = dim_label(tr, id);
        let mut groups: Vec<(String, usize)> = Vec::new();
        for r in runs {
            let Some(v) = key(r).filter(|v| !v.is_empty()) else { continue };
            match groups.iter_mut().find(|(g, _)| *g == v) {
                Some((_, n)) => *n += 1,
                None => groups.push((v, 1)),
            }
        }
        if groups.is_empty() {
            continue;
        }
        if groups.len() == 1 {
            let (v, _) = &groups[0];
            // 英字の名前(TCS・ABS)の後ろだけ空白を入れる(日本語の文の続き方)
            let sep = if nm.is_ascii() { " " } else { "" };
            only.push(tr.t("cond-only", &[("name", txt(&nm)), ("sep", txt(sep)), ("v", txt(v))]));
            continue;
        }
        // 条件ごとの行(中央値の速い順)。チャートが無いのは走行が 3 回未満のときだけなので、中央値は使われない
        let rows: Vec<CondRow> = match conds.iter().find(|c| c.name == nm) {
            Some(c) => c.rows.clone(),
            None => groups
                .iter()
                .map(|(g, n)| CondRow { group: g.clone(), n: *n, median: f64::NAN, best: f64::NAN })
                .collect(),
        };
        let ok: Vec<&CondRow> = rows.iter().filter(|r| r.n >= MIN_GROUP).collect();
        let few: Vec<&CondRow> = rows.iter().filter(|r| r.n < MIN_GROUP).collect();
        if ok.len() >= 2 {
            let fast = ok[0];
            let slow = ok[ok.len() - 1];
            let d = slow.median - fast.median;
            let detail = tr.t(
                "cond-detail",
                &[
                    ("g1", txt(&fast.group)),
                    ("t1", txt(fmt_t(fast.median, false))),
                    ("r1", txt(tr.t("runs-count", &[("n", int_arg(fast.n as i64))]))),
                    ("g2", txt(&slow.group)),
                    ("t2", txt(fmt_t(slow.median, false))),
                    ("r2", txt(tr.t("runs-count", &[("n", int_arg(slow.n as i64))]))),
                ],
            );
            let few_text = if few.is_empty() {
                String::new()
            } else {
                let list = few.iter().map(|r| r.group.as_str()).collect::<Vec<_>>().join(&tr.t("list-sep", &[]));
                tr.t("cond-few-note", &[("list", txt(list))])
            };
            let text = if d >= 0.05 {
                tr.t("cond-faster", &[("name", txt(&nm)), ("g", txt(&fast.group))])
            } else {
                tr.t("cond-same", &[("name", txt(&nm)), ("g1", txt(&fast.group)), ("g2", txt(&slow.group))])
            };
            diffs.push((d, item(text, detail + &few_text)));
        } else {
            let items_text: Vec<String> = few
                .iter()
                .map(|r| tr.t("cond-wait-item", &[("g", txt(&r.group)), ("n", int_arg(r.n as i64))]))
                .collect();
            let text = tr.t("cond-wait", &[("name", txt(&nm)), ("list", txt(items_text.join(&tr.t("list-sep", &[]))))]);
            waits.push(item(text, tr.t("cond-wait-detail", &[("min", int_arg(MIN_GROUP as i64))])));
        }
    }
    // 差の大きい順(同じなら先に出た順)
    diffs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut items: Vec<Option<Item>> = diffs.iter().map(|(_, i)| Some(i.clone())).collect();
    items.extend(waits.into_iter().map(Some));
    let (head, mut note) = if !diffs.is_empty() {
        let any = diffs.iter().any(|(d, _)| *d >= 0.05);
        (
            tr.t(if any { "cond-head-diff" } else { "cond-head-small" }, &[]),
            Some(tr.t("cond-timing-note", &[])),
        )
    } else {
        (tr.t("cond-head-none", &[]), None)
    };
    if !only.is_empty() {
        let tail = tr.t("cond-tail", &[("list", txt(only.join(&tr.t("list-comma", &[]))))]);
        note = Some(match note {
            Some(n) => format!("{n} {tail}"),
            None => tail,
        });
    }
    Some(verdict(head, items, note))
}
