//! ひとこと総評(Python 版 charts.py の verdict_*)。データから決まりで作る。
//! 形: 1 行目に太字の結論(head)、その下に最大 2 行(items)、注は小さく(note)。
//! 数値(秒・割合)は本文に書かず、行に触れたときのツールチップ(detail)に回す。回数が足りないときは、あと何回かを言う。

use serde::Serialize;

use super::fmt::{fmt_d, fmt_t, head, pct, when};
use super::runs::Run;
use super::sections::{section_kind, Compare};
use super::stats::{first_max_by, first_min_by, median, py_sum};
use crate::i18n::{int_arg, s as txt, Tr};

/// 調子の傾向: 直近 5 回とその前の 5 回を比べるのに要る走行の数。
pub const MIN_TREND: usize = 10;
/// 区間の癖: 全区間がそろった走行の数。
pub const MIN_SECTIONS: usize = 5;
/// 伸びしろ 1 位が 2 位のこれ倍以上なら「最も大きい」と言う。届かなければ並べて言う。
pub const CLEAR_LEAD: f64 = 1.15;

/// 総評の 1 行。
#[derive(Serialize, Clone)]
pub struct Item {
    pub text: String,
    pub detail: String,
}

/// 総評 1 つ。
#[derive(Serialize, Clone)]
pub struct Verdict {
    pub head: String,
    pub items: Vec<Item>,
    pub note: Option<String>,
    pub head_detail: Option<String>,
}

pub fn item(text: impl Into<String>, detail: impl Into<String>) -> Item {
    Item { text: text.into(), detail: detail.into() }
}

/// 総評を作る(行は最大 2 つ。空の行は除く)。
pub fn verdict(head: impl Into<String>, items: Vec<Option<Item>>, note: Option<String>) -> Verdict {
    Verdict {
        head: head.into(),
        items: items.into_iter().flatten().take(2).collect(),
        note,
        head_detail: None,
    }
}

/// 推移: 調子の向き(直近 5 回とその前の 5 回の中央値)と、自己ベストの時期。
pub fn verdict_trend(tr: Tr, runs: &[Run], car: &str) -> Option<Verdict> {
    if runs.len() < 2 {
        return None;
    }
    let pb = first_min_by(runs, |r| r.time).expect("2 回以上ある");
    let since = runs.iter().filter(|r| r.n > pb.n).count();
    let pb_text = if since == 0 {
        tr.t("verdict-pb-latest", &[("n", int_arg(pb.n))])
    } else {
        tr.t(
            "verdict-pb-since",
            &[("n", int_arg(pb.n)), ("date", txt(head(&when(tr, &pb.taken_at), 10))), ("since", int_arg(since as i64))],
        )
    };
    let pb_item = item(pb_text, tr.t("verdict-pb-detail", &[("car", txt(car)), ("time", txt(fmt_t(pb.time, false)))]));
    if runs.len() < MIN_TREND {
        return Some(verdict(
            tr.t("verdict-trend-few-head", &[]),
            vec![Some(pb_item)],
            Some(tr.t("verdict-trend-few-note", &[("n", int_arg((MIN_TREND - runs.len()) as i64))])),
        ));
    }
    let n = runs.len();
    let m1 = median(&runs[n - 5..].iter().map(|r| r.time).collect::<Vec<_>>());
    let m0 = median(&runs[n - 10..n - 5].iter().map(|r| r.time).collect::<Vec<_>>());
    let d = m1 - m0;
    let detail = tr.t(
        "verdict-trend-detail",
        &[("m1", txt(fmt_t(m1, false))), ("m0", txt(fmt_t(m0, false))), ("d", txt(fmt_d(d)))],
    );
    let (head_key, text_key) = if d.abs() < m0 * 0.005 {
        ("verdict-trend-flat-head", "verdict-trend-flat")
    } else if d < 0.0 {
        ("verdict-trend-up-head", "verdict-trend-up")
    } else {
        ("verdict-trend-down-head", "verdict-trend-down")
    };
    Some(verdict(tr.t(head_key, &[]), vec![Some(item(tr.t(text_key, &[]), detail)), Some(pb_item)], None))
}

/// 区間分析: どこを詰めると一番縮むか(伸びしろ)。そこがどんな区間か。最新の走りの遅れどころ。
/// n_complete は全区間がそろった走行の数(省けば cp の n_runs)。
pub fn verdict_sections(tr: Tr, cp: &Compare, n_complete: Option<usize>) -> Option<Verdict> {
    let n = n_complete.unwrap_or(cp.n_runs);
    let (ns, gain) = (&cp.ns, &cp.gain);
    let (lat, reference) = (&cp.latest_run, &cp.ref_run);
    let mut late: Option<Item> = None;
    if lat.id != reference.id && lat.n > reference.n {
        // 最新の走行が自己ベストなら、遅れどころは言わない
        let diff = |x: &i64| lat.splits[x] - reference.splits[x];
        let worst = *first_max_by(ns, diff).expect("区間がある");
        let dl = lat.splits[&worst] - reference.splits[&worst];
        if dl > 0.0005 {
            late = Some(item(
                tr.t("sections-late", &[("n", int_arg(lat.n)), ("k", int_arg(worst))]),
                tr.t("sections-late-detail", &[("sec", txt(fmt_d(dl)))]),
            ));
        }
    }
    if n < MIN_SECTIONS {
        return Some(verdict(
            tr.t("sections-few-head", &[]),
            vec![late],
            Some(tr.t("sections-few-note", &[("min", int_arg(MIN_SECTIONS as i64)), ("n", int_arg(n as i64))])),
        ));
    }
    let mut order = ns.clone();
    order.sort_by(|a, b| gain[b].total_cmp(&gain[a]));
    let total = {
        let s: f64 = py_sum(gain.values().copied());
        if s == 0.0 { 1.0 } else { s }
    };
    let tops: Vec<i64> = if order.len() > 1 && gain[&order[0]] < gain[&order[1]] * CLEAR_LEAD {
        order[..2].to_vec()
    } else {
        order[..1].to_vec()
    };
    let title = if tops.len() == 2 {
        tr.t("sections-title-two", &[("a", int_arg(tops[0])), ("b", int_arg(tops[1]))])
    } else {
        tr.t("sections-title-one", &[("a", int_arg(tops[0]))])
    };
    let kinds: Vec<(String, String, String)> = tops.iter().map(|k| section_kind(tr, cp, *k)).collect();
    let details: Vec<String> = tops
        .iter()
        .zip(&kinds)
        .map(|(k, (_, _, d))| {
            let base = tr.t(
                "sections-gain-detail",
                &[("k", int_arg(*k)), ("sec", txt(format!("{:.1}", gain[k]))), ("pct", txt(pct(gain[k] / total)))],
            );
            if d.is_empty() { base } else { format!("{base}\n{d}") }
        })
        .collect();
    let mut items: Vec<Option<Item>> = Vec::new();
    if tops.len() == 2 && !kinds[0].0.is_empty() && kinds[0].0 == kinds[1].0 {
        // 2 区間とも同じ性格なら 1 行にまとめる
        items.push(Some(item(
            tr.t(
                "sections-same-kind",
                &[
                    ("a", int_arg(tops[0])),
                    ("b", int_arg(tops[1])),
                    ("kind", txt(&kinds[0].0)),
                    ("todo", txt(&kinds[0].1)),
                ],
            ),
            details.join("\n"),
        )));
    } else {
        for ((k, (kind, todo, _)), detail) in tops.iter().zip(&kinds).zip(&details) {
            let text = if kind.is_empty() {
                tr.t("sections-gap-line", &[("k", int_arg(*k))])
            } else {
                tr.t("sections-kind-line", &[("k", int_arg(*k)), ("kind", txt(kind)), ("todo", txt(todo))])
            };
            items.push(Some(item(text, detail.clone())));
        }
    }
    if items.len() < 2 {
        items.push(late);
    }
    Some(verdict(title, items, None))
}
