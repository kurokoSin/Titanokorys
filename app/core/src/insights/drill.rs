//! 弱点を鍛えるステージ(Python 版 insights.py の window_features と drill)。
//! 全ステージ(未走行も)のペースノートを約 1 km ずつに区切り、弱点の傾向で出した倍率を当てはめて平均する(見込み)。
//! 倍率はそのステージの路面の値を使う(その路面で数が足りない種類は全体の値)。

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use rusqlite::Connection;
use serde::Serialize;

use super::weakness::{is_weak, Row, Weakness};
use super::{surface_group, surface_label, DENSE};
use crate::charts::course::{corners, course_km, fast_zones, hazard_name, hazards, marks, Corner, HARD};
use crate::charts::fmt::py_float;
use crate::charts::stats::{first_mode, mean_exact, py_sum};
use crate::charts::verdict::{item, verdict, Item, Verdict};
use crate::i18n::{int_arg, s as txt, Tr};

/// ステージの行: (id, 名前, 日本語名, 距離, 路面, ラリー, 走行数)。
type StageRow = (i64, String, Option<String>, Option<f64>, Option<String>, Option<String>, usize);

/// 走っていないステージには区間タイムが無いので、コースをこの長さ(km)ずつに区切って種類を決める。
const DRILL_WINDOW: f64 = 1.0;
/// 絞り込みごとに出す数。
pub const DRILL_TOP: usize = 10;
/// 路面の並び(表示のための一覧)。
const SHAPE_SURFACES: [&str; 4] = ["tarmac", "gravel", "snow", "unknown"];

/// 路面の選び方の 1 つ(画面のボタン用。id は絞り込みの値、label は表示)。
#[derive(Serialize, Clone)]
pub struct Choice {
    pub id: &'static str,
    pub label: String,
}

/// 見込みの一覧の 1 行。
#[derive(Serialize)]
pub struct DrillRow {
    pub rank: usize,
    pub stage: String,
    pub stage_ja: Option<String>,
    pub rally: Option<String>,
    pub n: usize,
    pub surface: &'static str,
    pub surface_label: String,
    pub length_km: Option<String>,
    pub score: f64,
    /// 見込みの横棒の長さ(%。表示の文字)
    pub meter: String,
    /// (要素の名前, コースに占める割合, 弱点か)
    pub feats: Vec<(String, f64, bool)>,
    pub href: Option<String>,
    /// 一番多い要素の番号(一言の集計に使う。画面には出さない)
    #[serde(skip)]
    pub first_key: &'static str,
}

#[derive(Serialize)]
pub struct Drill {
    pub rows: Vec<DrillRow>,
    pub top_n: usize,
    pub lo: f64,
    pub hi: f64,
    pub verdict: Verdict,
    pub surfaces: Vec<Choice>,
}

/// コースを DRILL_WINDOW km ずつに区切り、区切りごとの手がかり(高速の割合・要素の密度)を返す(Python の window_features)。
/// 密度は後で全ステージの平均と比べて種類に直す。
fn window_features(notes: &[(f64, String)], length_km: Option<f64>) -> Vec<HashMap<&'static str, f64>> {
    let cs: Vec<Corner> = corners(notes);
    let mut hz = hazards(notes);
    hz.extend(marks(notes));
    let total = course_km(notes, length_km);
    let zones = fast_zones(&cs, total);
    let hard: Vec<f64> = cs.iter().filter(|c| c.angle >= HARD).map(|c| c.km).collect();
    let n = ((total / DRILL_WINDOW).round_ties_even() as i64).max(1) as usize;
    let w = total / n as f64;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b) = (i as f64 * w, (i + 1) as f64 * w);
        let fast = py_sum(zones.iter().map(|(z0, z1)| 0f64.max(b.min(*z1) - a.max(*z0)))) / w;
        let dense = hard.iter().filter(|km| a <= **km && **km < b).count() as f64 / w;
        let mut f: HashMap<&'static str, f64> = HashMap::new();
        f.insert("fast", fast);
        f.insert("dense", dense);
        for h in hz.iter().filter(|h| a <= h.km && h.km < b) {
            *f.entry(h.kind).or_insert(0.0) += 1.0 / w;
        }
        out.push(f);
    }
    out
}

/// 要素の短い名前(「ジャンクションが多い区間」→「ジャンクション」。Python の names)。
fn feat_name(tr: Tr, key: &str) -> String {
    match key {
        "fast" => tr.t("drill-feat-fast", &[]),
        "dense" => tr.t("cat-dense-short", &[]),
        kind => hazard_name(tr, kind),
    }
}

/// 見込みを出す(Python の drill)。弱点の傾向(weak)が無ければ None。reach は学習曲線の「3% 以内の本数」。
pub fn drill(
    tr: Tr,
    con: &Connection,
    weak: Option<&Weakness>,
    stage_url: &dyn Fn(&str, Option<&str>) -> String,
    reach: Option<usize>,
) -> Result<Option<Drill>> {
    let Some(weak) = weak else { return Ok(None) };
    // 倍率の基準: 全体の弱点の傾向のうち、使える種類(開始の区間は除く)
    let base: Vec<&Row> = weak.rows.iter().filter(|r| r.enough && r.key != "start").collect();
    if base.is_empty() {
        return Ok(None);
    }
    let base_map: HashMap<&str, &Row> = base.iter().map(|r| (r.key, *r)).collect();
    // ステージの路面で出した倍率(その路面で数が足りない種類は全体の値)
    let ratio_of = |sf: &str, key: &str| -> &Row {
        weak.surfaces
            .iter()
            .find(|s| s.name == sf)
            .and_then(|s| s.result.as_ref())
            .and_then(|res| res.rows.iter().find(|x| x.key == key && x.enough && x.key != "start"))
            .unwrap_or_else(|| base_map[key])
    };

    let stages: Vec<StageRow> = {
        let mut stmt = con.prepare(
            "SELECT s.id, s.name, s.name_ja, s.length_km, COALESCE(s.surface_detail, s.surface) AS surface, ra.name AS rally, \
             (SELECT COUNT(*) FROM runs r WHERE r.stage_id = s.id AND r.stale = 0 AND r.retired = 0) AS n \
             FROM stages s LEFT JOIN rallies ra ON ra.id = s.rally_id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get::<_, i64>(6)? as usize))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };
    let mut notes: HashMap<i64, Vec<(f64, String)>> = HashMap::new();
    {
        let mut stmt = con.prepare("SELECT stage_id, km, note FROM pacenotes ORDER BY stage_id, seq")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?)))?;
        for row in rows {
            let (sid, km, note) = row?;
            notes.entry(sid).or_default().push((km, note));
        }
    }
    // 窓(区切り)ごとの手がかりを、ステージの順に
    let wins: Vec<(usize, Vec<HashMap<&'static str, f64>>)> = stages
        .iter()
        .enumerate()
        .filter_map(|(i, s)| notes.get(&s.0).filter(|n| !n.is_empty()).map(|n| (i, window_features(n, s.3))))
        .collect();
    let all_w: Vec<&HashMap<&'static str, f64>> = wins.iter().flat_map(|(_, fs)| fs.iter()).collect();
    if all_w.is_empty() {
        return Ok(None);
    }
    let avg: HashMap<&str, f64> = base
        .iter()
        .map(|r| r.key)
        .filter(|k| *k != "fast")
        .map(|k| {
            let total = py_sum(all_w.iter().map(|f| f.get(k).copied().unwrap_or(0.0)));
            (k, total / all_w.len() as f64)
        })
        .collect();

    let mut out: Vec<DrillRow> = Vec::new();
    for (i, fs) in &wins {
        let (_, name, name_ja, length_km, surface, rally, n) = &stages[*i];
        let sf = surface_group(surface.as_deref());
        let weak_keys: HashSet<&str> = base.iter().map(|r| r.key).filter(|k| is_weak(ratio_of(sf, k))).collect();
        let mut exp: Vec<f64> = Vec::with_capacity(fs.len());
        let mut share: Vec<(&str, f64)> = Vec::new();
        for f in fs {
            let cats_here: Vec<&str> = base
                .iter()
                .map(|r| r.key)
                .filter(|k| {
                    if *k == "fast" {
                        f.get("fast").copied().unwrap_or(0.0) >= 0.6
                    } else {
                        let a = avg.get(k).copied().unwrap_or(0.0);
                        a != 0.0 && f.get(k).copied().unwrap_or(0.0) >= a * DENSE
                    }
                })
                .collect();
            exp.push(if cats_here.is_empty() {
                1.0
            } else {
                let ratios: Vec<f64> = cats_here.iter().map(|k| ratio_of(sf, k).ratio).collect();
                mean_exact(&ratios)
            });
            for k in cats_here {
                let add = 1.0 / fs.len() as f64;
                match share.iter_mut().find(|(x, _)| *x == k) {
                    Some(s) => s.1 += add,
                    None => share.push((k, add)),
                }
            }
        }
        // そのステージに多い「長さの割に失いやすい種類」(倍率 > 1)を、コースに占める割合の大きい順に 2 つ
        let mut feats: Vec<(f64, &str)> = share
            .iter()
            .filter(|(k, _)| ratio_of(sf, k).ratio > 1.0)
            .map(|(k, sh)| (*sh, *k))
            .collect();
        feats.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(b.1.cmp(a.1)));
        feats.truncate(2);
        let feat_rows: Vec<(String, f64, bool)> = feats
            .iter()
            .map(|(sh, k)| (feat_name(tr, k), *sh, weak_keys.contains(k)))
            .collect();
        out.push(DrillRow {
            rank: 0,
            stage: name.clone(),
            stage_ja: name_ja.clone(),
            rally: rally.clone(),
            n: *n,
            surface: sf,
            surface_label: surface_label(tr, sf),
            length_km: length_km.map(py_float),
            score: mean_exact(&exp),
            meter: String::new(),
            feats: feat_rows,
            href: (*n > 0).then(|| stage_url(name, None)),
            first_key: feats.first().map_or("", |(_, k)| k),
        });
    }
    // 見込みの大きい順(同じなら先の並び)
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    for (i, x) in out.iter_mut().enumerate() {
        x.rank = i + 1;
    }
    let (Some(first), Some(last)) = (out.first(), out.last()) else { return Ok(None) };
    let (lo, hi) = (last.score, first.score);
    let denom = if hi - lo == 0.0 { 1.0 } else { hi - lo };
    for x in out.iter_mut() {
        x.meter = py_float(crate::charts::fmt::round_to((x.score - lo) / denom * 100.0, 0));
    }

    // 一言: 上位の路面が偏っていれば、弱点が路面のせいかもしれないと添える
    let top: Vec<&DrillRow> = out.iter().take(DRILL_TOP).collect();
    let surf = first_mode(&top.iter().map(|x| x.surface).collect::<Vec<&str>>()).unwrap_or("");
    let biased = top.iter().filter(|x| x.surface == surf).count() as f64 >= 0.8 * top.len() as f64;
    // 上位 10 に多い「路面 × 要素」を言う(例: グラベルで高速区間が多いステージ)
    let firsts: Vec<&str> = top.iter().filter(|x| !x.feats.is_empty()).map(|x| x.first_key).collect();
    let feat = first_mode(&firsts).unwrap_or_default();
    let mut items: Vec<Option<Item>> = Vec::new();
    let head = if feat.is_empty() {
        tr.t("drill-head-none", &[])
    } else {
        let label = if feat == "fast" { tr.t("drill-head-fast", &[]) } else { feat_name(tr, feat) };
        tr.t("drill-head", &[("surf", txt(surface_label(tr, surf))), ("label", txt(label))])
    };
    let score_text = |v: f64| tr.t("drill-score", &[("v", txt(format!("{v:.2}")))]);
    if let Some(fresh) = out.iter().find(|x| x.n == 0) {
        let how = match reach {
            Some(r) => tr.t("drill-how-reach", &[("n", int_arg(r as i64))]),
            None => tr.t("drill-how-none", &[]),
        };
        items.push(Some(item(
            tr.t(
                "drill-fresh",
                &[
                    ("stage", txt(&fresh.stage)),
                    ("rally", txt(fresh.rally.as_deref().unwrap_or(""))),
                    ("how", txt(how)),
                ],
            ),
            score_text(fresh.score),
        )));
    }
    if let Some(driven) = out.iter().find(|x| x.n > 0) {
        items.push(Some(item(
            tr.t(
                "drill-driven",
                &[("stage", txt(&driven.stage)), ("runs", txt(tr.t("runs-count", &[("n", int_arg(driven.n as i64))])))],
            ),
            score_text(driven.score),
        )));
    }
    let mut note = tr.t(
        "drill-note",
        &[
            ("n", int_arg(out.len() as i64)),
            ("lo", txt(format!("{lo:.2}"))),
            ("hi", txt(format!("{hi:.2}"))),
        ],
    );
    if biased {
        note += &tr.t("drill-biased", &[("surf", txt(surface_label(tr, surf)))]);
    }
    let surfaces: Vec<Choice> = SHAPE_SURFACES
        .iter()
        .copied()
        .filter(|s| out.iter().any(|x| x.surface == *s))
        .map(|s| Choice { id: s, label: surface_label(tr, s) })
        .collect();
    Ok(Some(Drill {
        rows: out,
        top_n: DRILL_TOP,
        lo,
        hi,
        verdict: verdict(head, items, Some(note)),
        surfaces,
    }))
}
