//! 時間帯とタイム(Python 版 insights.py の time_of_day・tod_svg・tod_hours_svg・tod_verdict)。
//! 各走行を、同じステージ・車を「別の日」に走った前後の走行(並び順で近い 3 本)の中央値と比べる。
//! 上達の分と、ステージ・車による違いを除くため。

use chrono::{Duration, NaiveDate, NaiveDateTime};
use serde::Serialize;

use super::Combo;
use crate::charts::fmt::{esc, fmt_g};
use crate::i18n::{int_arg, s as txt, Tr};
use crate::charts::runs::Run;
use crate::charts::stats::{first_max_by, median, ticks};
use crate::charts::svg::{tip_attr, Margin, Svg};
use crate::charts::verdict::{item, verdict, Item, Verdict};
use crate::pyrandom::PyRandom;

/// 時間帯ごとに、これ未満の走行数では言い切らない。
pub const MIN_TOD_RUNS: usize = 15;
/// 比べる相手より 5% 以上遅い走行を「崩れた走行」とする。
pub(super) const TOD_CRASH: f64 = 0.05;
/// 中央値が 1% 以上離れ、80% の幅が 0 をまたがないときだけ「速め・遅め」と言う。
pub(super) const TOD_CLEAR: f64 = 0.01;
/// 比べる相手: 同じ組を別の日に走った、並び順で近い走行をこの数まで。
pub(super) const TOD_NEIGHBORS: usize = 3;
/// 1 日の区切り(この時刻より前は前の日として数える。夜から続けて走ることが多い)。
const DAY_START: i64 = 5;
/// 時間帯の幅の標本数(弱点の傾向と同じ 300)。
const BOOT: usize = super::BOOT;

/// (名前, 始まりの時, 終わりの時)。朝と昼は走行が少ないのでまとめる。
const TOD_BANDS: [(&str, i64, i64); 4] = [("day", 5, 18), ("evening", 18, 21), ("night", 21, 24), ("late", 0, 5)];

/// 時間帯の名前(言語に合わせて)。id は TOD_BANDS の名前。
fn band_label(tr: Tr, id: &str) -> String {
    tr.t(&format!("tod-band-{id}"), &[])
}

/// 時間帯 1 つぶんの結果。走行が無ければ med などは使わない。
pub struct Band {
    pub name: String,
    pub hours: String,
    pub n: usize,
    pub enough: bool,
    pub med: f64,
    pub lo: f64,
    pub hi: f64,
    pub crash: f64,
    /// "slow"(遅め) / "fast"(速め) / ""
    pub tag: &'static str,
}

#[derive(Serialize)]
pub struct Tod {
    pub svg: String,
    pub hours_svg: String,
    pub verdict: Verdict,
}

/// 時間帯の名前(TOD_BANDS の区切り)。
fn band_index(hour: usize) -> usize {
    TOD_BANDS.iter().position(|(_, a, b)| (*a..*b).contains(&(hour as i64))).expect("0〜23 時はどれかの時間帯に入る")
}

/// 日時の「時」(taken_at の 11〜13 文字目)。読めなければ None。
fn hour_of(taken_at: &str) -> Option<usize> {
    taken_at.get(11..13)?.parse::<usize>().ok().filter(|h| *h < 24)
}

/// 遊んだ日(5 時より前は前の日)。読めなければ None。
pub(super) fn play_day(taken_at: &str) -> Option<NaiveDate> {
    let dt = NaiveDateTime::parse_from_str(taken_at, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(taken_at, "%Y-%m-%d %H:%M"))
        .ok()?;
    Some((dt - Duration::hours(DAY_START)).date())
}

/// 走る時間帯でタイムが変わるか(Python の time_of_day)。走行が 30 本に満たなければ None。
pub fn time_of_day(tr: Tr, combos: &[Combo]) -> Option<Tod> {
    let mut hours = [0usize; 24];
    let mut devs: Vec<Vec<f64>> = vec![Vec::new(); TOD_BANDS.len()];
    for c in combos {
        // 日時の分からない走行は使わない
        let rs: Vec<(&Run, usize, NaiveDate)> = c
            .runs
            .iter()
            .filter(|r| !r.taken_at.is_empty() && !r.taken_at.starts_with("0000"))
            .filter_map(|r| Some((r, hour_of(&r.taken_at)?, play_day(&r.taken_at)?)))
            .collect();
        for (_, h, _) in &rs {
            hours[*h] += 1;
        }
        for (i, (r, h, day)) in rs.iter().enumerate() {
            let mut others: Vec<(usize, f64)> = rs
                .iter()
                .enumerate()
                .filter(|(_, (_, _, d))| d != day)
                .map(|(j, (x, _, _))| (i.abs_diff(j), x.time))
                .collect();
            if others.len() < 2 {
                continue;
            }
            others.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)));
            let near: Vec<f64> = others.iter().take(TOD_NEIGHBORS).map(|o| o.1).collect();
            let m = median(&near);
            devs[band_index(*h)].push(r.time / m - 1.0);
        }
    }
    let total: usize = devs.iter().map(Vec::len).sum();
    if total < MIN_TOD_RUNS * 2 {
        return None;
    }
    let mut rng = PyRandom::new(1);
    let mut rows: Vec<Band> = Vec::new();
    for (bi, (name, a, b)) in TOD_BANDS.iter().enumerate() {
        let v = &devs[bi];
        let n = v.len();
        let enough = n >= MIN_TOD_RUNS;
        let mut row = Band {
            name: band_label(tr, name),
            hours: tr.t("tod-hours", &[("a", int_arg(*a)), ("b", int_arg(*b))]),
            n,
            enough,
            med: 0.0,
            lo: 0.0,
            hi: 0.0,
            crash: 0.0,
            tag: "",
        };
        if !v.is_empty() {
            let mut boot: Vec<f64> = (0..BOOT).map(|_| median(&rng.choices(v, v.len()))).collect();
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
        rows.push(row);
    }
    let all_dev: Vec<f64> = devs.iter().flatten().copied().collect();
    let crash_all = all_dev.iter().filter(|x| **x >= TOD_CRASH).count() as f64 / all_dev.len() as f64;
    Some(Tod {
        svg: tod_svg(tr, &rows, &tr.t("tod-label", &[])),
        hours_svg: tod_hours_svg(tr, &hours),
        verdict: tod_verdict(tr, &rows, crash_all, total),
    })
}

/// 時間帯ごとの横棒(0 から左右)。線は 80% の幅。右に走行数と崩れた走行の割合を書く(Python の tod_svg)。
/// 集中力の持続(stamina)でも使う。label は図の名前。
pub(super) fn tod_svg(tr: Tr, rows: &[Band], label: &str) -> String {
    let row_h = 34.0;
    let shown: Vec<&Band> = rows.iter().filter(|r| r.n > 0).collect();
    let mut svg = Svg::new(
        40.0 + row_h * shown.len() as f64 + 30.0,
        label,
        Margin { left: 130.0, right: 180.0, top: 24.0, bottom: 30.0 },
    );
    let (l, r, t, b) = (svg.l, svg.r, svg.t, svg.b);
    let vmax = shown.iter().flat_map(|x| [x.lo, x.hi, x.med]).map(f64::abs).fold(f64::NEG_INFINITY, f64::max);
    let lim = 0.02f64.max(vmax * 1.15);
    let x_of = |v: f64| l + (r - l) * (v + lim) / (2.0 * lim);
    for tick in ticks(-lim * 100.0, lim * 100.0, 6.0) {
        let x = x_of(tick / 100.0);
        svg.add(format!(r#"<line class="gridline" x1="{x:.1}" x2="{x:.1}" y1="{t}" y2="{b}"/>"#));
        let label = if tick != 0.0 { format!("{}%", fmt_g(tick, true)) } else { "0".to_string() };
        svg.vtick(x, &label, None);
    }
    let x0 = x_of(0.0);
    svg.add(format!(
        r#"<line class="axis" x1="{x0:.1}" x2="{x0:.1}" y1="{y1}" y2="{b}" stroke-width="2"/><text class="tick" x="{xl:.1}" y="{ty}">{fast}</text><text class="tick" x="{xr:.1}" y="{ty}" text-anchor="end">{slow}</text><text class="tick" x="{xc}" y="{ty}">{count}</text>"#,
        y1 = t - 8.0,
        xl = x_of(-lim),
        xr = x_of(lim),
        xc = r + 28.0,
        ty = t - 12.0,
        fast = esc(&tr.t("tod-axis-fast", &[])),
        slow = esc(&tr.t("tod-axis-slow", &[])),
        count = esc(&tr.t("tod-axis-count", &[]))
    ));
    for (i, row) in shown.iter().enumerate() {
        let yc = t + row_h * i as f64 + row_h / 2.0;
        let dim = if row.enough { "" } else { r#" opacity="0.45""# };
        svg.add(format!(
            r#"<text class="rowlabel" x="{x}" y="{yc:.1}" text-anchor="end"{dim}>{name}</text><text class="tick" x="{x}" y="{y2:.1}" text-anchor="end"{dim}>{hours}</text>"#,
            x = l - 10.0,
            y2 = yc + 13.0,
            name = esc(&row.name),
            hours = row.hours
        ));
        let (xa, xb) = {
            let (p, q) = (x0, x_of(row.med));
            (p.min(q), p.max(q))
        };
        let slot = if row.tag == "slow" { 2 } else { 1 };
        let fill = if row.enough { format!("var(--series-{slot})") } else { "var(--text-secondary)".to_string() };
        svg.add(format!(
            r#"<rect x="{xa:.1}" y="{y:.1}" width="{w:.1}" height="16" rx="3" style="fill: {fill}"{dim}/>"#,
            y = yc - 8.0,
            w = (xb - xa).max(1.0)
        ));
        svg.add(format!(
            r#"<line x1="{a:.1}" x2="{b2:.1}" y1="{yc:.1}" y2="{yc:.1}" style="stroke: var(--text-primary)" stroke-width="1.5"{dim}/>"#,
            a = x_of(row.lo),
            b2 = x_of(row.hi)
        ));
        if !row.tag.is_empty() {
            let right = row.tag == "slow";
            let xt = if right {
                x_of(row.hi.max(row.med).max(0.0)) + 6.0
            } else {
                x_of(row.lo.min(row.med).min(0.0)) - 6.0
            };
            svg.add(format!(
                r#"<text class="val" x="{xt:.1}" y="{y:.1}" font-weight="700" text-anchor="{anchor}">{tag}</text>"#,
                y = yc + 4.0,
                anchor = if right { "start" } else { "end" },
                tag = esc(&tag_label(tr, row.tag))
            ));
        }
        svg.add(format!(
            r#"<text class="val" x="{x}" y="{y:.1}"{dim}>{count}</text>"#,
            x = r + 28.0,
            y = yc + 4.0,
            count = esc(&tr.t(
                "tod-count",
                &[
                    ("n", int_arg(row.n as i64)),
                    ("crash", txt(format!("{:.0}", row.crash * 100.0))),
                    ("small", txt(if row.enough { String::new() } else { tr.t("tod-few", &[]) })),
                ],
            ))
        ));
        // hours が空(集中力の持続)なら、名前に括弧を付けない
        let tip = tr.t(
            if row.hours.is_empty() { "stamina-tip-row" } else { "tod-tip-row" },
            &[
                ("name", txt(&row.name)),
                ("hours", txt(&row.hours)),
                ("med", txt(format!("{:+.1}", row.med * 100.0))),
                ("lo", txt(format!("{:+.1}", row.lo * 100.0))),
                ("hi", txt(format!("{:+.1}", row.hi * 100.0))),
                ("n", int_arg(row.n as i64)),
                ("crash", txt(format!("{:.0}", row.crash * 100.0))),
            ],
        );
        svg.add(format!(
            r#"<rect class="hit" x="0" y="{y:.1}" width="720" height="34" {tip}/>"#,
            y = yc - 17.0,
            tip = tip_attr(&tip)
        ));
    }
    svg.render()
}

/// 何時に走っているか(1 時間ごとの走行数)。5 時から始めて、夜から深夜を続けて見せる(Python の tod_hours_svg)。
fn tod_hours_svg(tr: Tr, hours: &[usize; 24]) -> String {
    let order: Vec<usize> = (0..24).map(|i| ((DAY_START as usize) + i) % 24).collect();
    let mut svg = Svg::new(170.0, &tr.t("tod-hours-label", &[]), Margin { left: 56.0, right: 16.0, top: 16.0, bottom: 36.0 });
    let (l, r, t, b) = (svg.l, svg.r, svg.t, svg.b);
    let top = hours.iter().copied().max().unwrap_or(0).max(1) as f64;
    let y_of = |v: f64| b - (b - t) * v / top;
    for tick in ticks(0.0, top, 4.0) {
        svg.hgrid(y_of(tick), &fmt_g(tick, false));
    }
    svg.baseline(None);
    let bw = (r - l) / 24.0;
    for (i, &h) in order.iter().enumerate() {
        let x = l + bw * i as f64;
        let n = hours[h];
        if n > 0 {
            let yn = y_of(n as f64);
            svg.add(format!(
                r#"<rect x="{:.1}" y="{yn:.1}" width="{:.1}" height="{:.1}" rx="2" style="fill: var(--series-1)"/>"#,
                x + 2.0,
                bw - 4.0,
                b - yn
            ));
            svg.add(format!(
                r#"<rect class="hit" x="{x:.1}" y="{t}" width="{bw:.1}" height="{}" {}/>"#,
                b - t,
                tip_attr(&tr.t("tod-tip-hour", &[("h", int_arg(h as i64)), ("n", int_arg(n as i64))]))
            ));
        }
        if h % 3 == 0 {
            svg.vtick(x + bw / 2.0, &tr.t("tod-hour-tick", &[("h", int_arg(h as i64))]), None);
        }
    }
    // 時間帯の区切り(破線)
    for (_, a, _) in TOD_BANDS.iter().skip(1) {
        let idx = order.iter().position(|h| *h as i64 == *a).expect("区切りの時は並びにある");
        let x = l + bw * idx as f64;
        svg.add(format!(r#"<line class="gridline" x1="{x:.1}" x2="{x:.1}" y1="{t}" y2="{b}" stroke-dasharray="3 3"/>"#));
    }
    svg.render()
}

/// 一言(Python の tod_verdict)。
fn tod_verdict(tr: Tr, rows: &[Band], crash_all: f64, n: usize) -> Verdict {
    let ok: Vec<&Band> = rows.iter().filter(|r| r.enough).collect();
    let tagged: Vec<&Band> = ok.iter().copied().filter(|r| !r.tag.is_empty()).collect();
    let detail = |r: &Band| {
        tr.t(
            "tod-detail",
            &[
                ("name", txt(&r.name)),
                ("hours", txt(&r.hours)),
                ("med", txt(format!("{:+.1}", r.med * 100.0))),
                ("lo", txt(format!("{:+.1}", r.lo * 100.0))),
                ("hi", txt(format!("{:+.1}", r.hi * 100.0))),
                ("n", int_arg(r.n as i64)),
            ],
        )
    };
    let mut items: Vec<Option<Item>> = Vec::new();
    let head;
    if let Some(r) = first_max_by(&tagged, |r| r.med.abs()) {
        let tag = tag_label(tr, r.tag);
        head = tr.t("tod-head-tag", &[("name", txt(&r.name)), ("hours", txt(&r.hours)), ("tag", txt(&tag))]);
        let mut by_size = tagged.clone();
        by_size.sort_by(|a, b| b.med.abs().partial_cmp(&a.med.abs()).unwrap_or(std::cmp::Ordering::Equal));
        if let Some(t) = by_size.get(1) {
            let also = tr.t(
                "tod-item-also",
                &[("name", txt(&t.name)), ("hours", txt(&t.hours)), ("tag", txt(tag_label(tr, t.tag)))],
            );
            items.push(Some(item(also, detail(t))));
        }
        let lead = if r.tag == "slow" { tr.t("tod-lead-slow", &[]) } else { tr.t("tod-lead-fast", &[]) };
        items.insert(
            0,
            Some(item(
                tr.t("tod-item-lead", &[("name", txt(&r.name)), ("tag", txt(&tag)), ("lead", txt(lead))]),
                detail(r),
            )),
        );
    } else {
        head = tr.t("tod-head-none", &[]);
        if let Some(r) = first_max_by(&ok, |r| r.med) {
            if r.med > 0.0 {
                items.push(Some(item(
                    tr.t("tod-slowest", &[("name", txt(&r.name)), ("hours", txt(&r.hours))]),
                    detail(r),
                )));
            }
        }
    }
    let threshold = (crash_all * 1.5).max(crash_all + 0.05);
    let crashy: Vec<&Band> = ok.iter().copied().filter(|r| r.crash >= threshold).collect();
    if let Some(r) = first_max_by(&crashy, |r| r.crash) {
        items.push(Some(item(
            tr.t("tod-crashy", &[("name", txt(&r.name)), ("hours", txt(&r.hours))]),
            tr.t(
                "tod-crashy-detail",
                &[("crash", txt(format!("{:.0}", r.crash * 100.0))), ("all", txt(format!("{:.0}", crash_all * 100.0)))],
            ),
        )));
    }
    let few: Vec<&str> = rows.iter().filter(|r| r.n > 0 && r.n < MIN_TOD_RUNS).map(|r| r.name.as_str()).collect();
    let mut note = tr.t("tod-note", &[("n", int_arg(n as i64))]);
    if !few.is_empty() {
        let list = few.join(tr.t("list-sep", &[]).as_str());
        note += &tr.t("tod-note-few", &[("list", txt(list)), ("min", int_arg(MIN_TOD_RUNS as i64))]);
    }
    verdict(head, items, Some(note))
}

/// 遅め・速めの文言(言語に合わせて)。
fn tag_label(tr: Tr, tag: &str) -> String {
    match tag {
        "slow" => tr.t("tod-tag-slow", &[]),
        _ => tr.t("tod-tag-fast", &[]),
    }
}
