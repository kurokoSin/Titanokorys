//! 練習の分析(Python 版 insights.py)。全ステージを通して、弱点の傾向・弱点を鍛えるステージ・
//! 練習の優先度マップ・学習曲線・時間帯とタイムを出す。単位はステージ × 車の「組」。
//! リタイア・スクショ無しの走行は使わない(charts::runs の読み方と同じ)。

pub mod drill;
pub mod learning;
pub mod priority;
pub mod stamina;
pub mod tod;
pub mod weakness;

use std::collections::HashMap;
use std::sync::OnceLock;

use anyhow::Result;
use regex::Regex;
use rusqlite::types::Value;
use rusqlite::Connection;
use serde::Serialize;

use crate::charts::runs::{load_all_runs, Run};

/// 弱点の傾向: 全区間がそろった走行がこれ以上ある組だけ使う(2 本だと区間ベストがほぼその 2 本で決まる)。
pub const MIN_WEAK_RUNS: usize = 3;
/// 区間の種類ごと: これ未満の区間数(または 3 ステージ未満)は「数が少ない」として言い切らない。
pub const MIN_CAT_SECTIONS: usize = 8;
pub const MIN_CAT_STAGES: usize = 3;
/// 80% の幅の下端がこれを超え、かつ倍率が WEAK_RATIO 以上なら「弱点」と言い切る。
pub const CLEAR_WEAK: f64 = 1.0;
/// 1.04 倍のような小さな差は、幅が 1 をまたがなくても言い切らない。
pub const WEAK_RATIO: f64 = 1.10;
/// 区間の中のその要素の密度が、全区間の平均のこれ倍以上なら「◯が多い区間」。
pub const DENSE: f64 = 1.5;
/// 路面ごとの弱点は、使える組がこれ以上ある路面だけ出す。
pub const MIN_SURFACE_COMBOS: usize = 6;
/// 学習曲線: これ以上走った組だけ使う。
pub const MIN_LEARN_RUNS: usize = 5;
/// 学習曲線: 何本目の点は、その本数まで走った組がこれ以上あるときだけ描く。
pub const MIN_LEARN_AT: usize = 5;
/// 学習曲線: 自己ベストの 3% 以内を「仕上がった」目安にする。
pub const NEAR: f64 = 0.03;
/// 学習曲線は 10 本目まで。
pub const LEARN_MAX: usize = 10;
/// 弱点の傾向の幅(80%)を出すための、組の選び直しの回数。
pub const BOOT: usize = 300;

/// 路面の大分類の番号(弱点を路面ごとに出す順。「unknown」は全体にだけ入れる)。名前は surface_label で言語に合わせる。
pub const SURFACES: [&str; 3] = ["tarmac", "gravel", "snow"];

/// 路面の大分類の名前(言語に合わせて)。
/// 車名が無い組の内部の名前(URL の car= に入る値なので変えない。画面に出すときは car_label で読み替える)。
pub const UNKNOWN_CAR: &str = "車不明";

/// 車名を画面に出す文(表示の言語)。車名が無い組は「車不明」の文にする。
pub fn car_label(tr: crate::i18n::Tr, car: &str) -> String {
    if car == UNKNOWN_CAR {
        tr.t("insights-car-unknown", &[])
    } else {
        car.to_string()
    }
}

pub fn surface_label(tr: crate::i18n::Tr, id: &str) -> String {
    tr.t(&format!("surface-{id}"), &[])
}

/// 組の元の行: (stage_id, car_id, ステージ名, 日本語名, 距離, 路面, 車名)。
type ComboRow = (i64, Option<i64>, String, Option<String>, Option<f64>, Option<String>, Option<String>);

/// 組(ステージ × 車)。
pub struct Combo {
    pub stage: String,
    pub stage_ja: Option<String>,
    pub car: String,
    pub stage_id: i64,
    pub car_id: Option<i64>,
    pub length_km: Option<f64>,
    /// 路面の大分類(tarmac / gravel / snow / unknown)
    pub surface: &'static str,
    /// 走行(古い順)
    pub runs: Vec<Run>,
    /// ペースノート(km, 記号)
    pub notes: Vec<(f64, String)>,
}

/// 路面の文字('79% Gravel / 13% Asphalt / 8% Dirt' など)から、一番多い大分類を選ぶ(Python の surface_group)。
pub fn surface_group(s: Option<&str>) -> &'static str {
    let Some(s) = s.filter(|s| !s.is_empty()) else { return "unknown" };
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(\d+)%\s*([A-Za-z ]+)").expect("正規表現"));
    let mut parts: Vec<(f64, String)> = re
        .captures_iter(s)
        .map(|c| (c[1].parse::<f64>().unwrap_or(0.0), c[2].to_string()))
        .collect();
    if parts.is_empty() {
        parts.push((100.0, s.to_string()));
    }
    // 順は ターマック・グラベル・スノー(同じ大きさなら先のもの。Python の max(share, key=share.get))
    const NAMES: [&str; 3] = ["tarmac", "gravel", "snow"];
    let mut share = [0.0f64; 3];
    for (pct, name) in parts {
        let n = name.to_lowercase();
        let g = if ["asphalt", "tarmac", "concrete", "cobble"].iter().any(|w| n.contains(w)) {
            0
        } else if ["snow", "ice"].iter().any(|w| n.contains(w)) {
            2
        } else {
            1
        };
        share[g] += pct;
    }
    let mut best = 0;
    for i in 1..3 {
        if share[i] > share[best] {
            best = i;
        }
    }
    NAMES[best]
}

/// 全組を読む(Python の load_combos)。組の並びは SQL の GROUP BY の順。
pub fn load_combos(con: &Connection) -> Result<Vec<Combo>> {
    let rows: Vec<ComboRow> = {
        let mut stmt = con.prepare(
            "SELECT r.stage_id, r.car_id, s.name AS stage, s.name_ja, s.length_km, \
             COALESCE(s.surface_detail, s.surface) AS surface, c.name AS car, COUNT(*) AS n \
             FROM runs r JOIN stages s ON s.id = r.stage_id LEFT JOIN cars c ON c.id = r.car_id \
             WHERE r.stale = 0 AND r.retired = 0 GROUP BY r.stage_id, r.car_id",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };
    let mut notes: HashMap<i64, Vec<(f64, String)>> = HashMap::new();
    {
        let mut stmt = con.prepare(
            "SELECT stage_id, km, note FROM pacenotes WHERE stage_id IN \
             (SELECT DISTINCT stage_id FROM runs WHERE stale = 0 AND retired = 0) ORDER BY stage_id, seq",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, String>(2)?)))?;
        for row in rows {
            let (sid, km, note) = row?;
            notes.entry(sid).or_default().push((km, note));
        }
    }
    let mut runs = load_all_runs(con)?;
    let mut out = Vec::with_capacity(rows.len());
    for (stage_id, car_id, stage, stage_ja, length_km, surface, car) in rows {
        out.push(Combo {
            stage,
            stage_ja,
            car: car.filter(|c| !c.is_empty()).unwrap_or_else(|| UNKNOWN_CAR.to_string()),
            stage_id,
            car_id,
            length_km,
            surface: surface_group(surface.as_deref()),
            runs: runs.remove(&(stage_id, car_id)).unwrap_or_default(),
            notes: notes.get(&stage_id).cloned().unwrap_or_default(),
        });
    }
    Ok(out)
}

/// 分析の元データが変わったかを見る目印(Python の data_key)。計算の結果を覚えるかどうかに使う。
pub fn data_key(con: &Connection) -> Result<String> {
    let sql = "SELECT (SELECT COUNT(*) || ':' || IFNULL(MAX(id), 0) || ':' || IFNULL(SUM(time_ms), 0) || ':' || SUM(retired) || ':' || SUM(stale) || ':' || IFNULL(SUM(car_id), 0) FROM runs), \
        (SELECT COUNT(*) || ':' || IFNULL(SUM(time_ms), 0) FROM splits), \
        (SELECT value FROM meta WHERE key = 'pacenotes'), \
        (SELECT COUNT(*) || ':' || IFNULL(SUM(length_km), 0) || ':' || group_concat(IFNULL(surface, '') || IFNULL(surface_detail, '') || IFNULL(name_ja, ''), '') FROM stages)";
    let mut stmt = con.prepare(sql)?;
    let key = stmt.query_row([], |r| {
        let parts: Vec<String> = (0..4).map(|i| value_text(r.get::<_, Value>(i).unwrap_or(Value::Null))).collect();
        Ok(parts.join("\u{1f}"))
    })?;
    Ok(key)
}

fn value_text(v: Value) -> String {
    match v {
        Value::Null => "NULL".to_string(),
        Value::Integer(i) => i.to_string(),
        Value::Real(f) => format!("{f:?}"),
        Value::Text(t) => t,
        Value::Blob(b) => format!("{b:?}"),
    }
}

/// 練習の分析の 1 画面ぶん(Python の insights.build の結果)。
#[derive(Serialize)]
pub struct Insights {
    pub n_combos: usize,
    pub n_runs: usize,
    pub weak: Option<weakness::Weakness>,
    pub drill: Option<drill::Drill>,
    pub priority: Option<priority::Priority>,
    pub learning: Option<learning::Learning>,
    pub tod: Option<tod::Tod>,
    pub stamina: Option<stamina::Stamina>,
    pub min_weak: usize,
    pub min_surface: usize,
    pub min_learn: usize,
    pub min_learn_at: usize,
    pub min_tod: usize,
    pub min_stamina: usize,
}

/// 分析を全部作る(Python の insights.build)。stage_url は (ステージ名, 車 または None) から URL を作る。
pub fn build(tr: crate::i18n::Tr, con: &Connection, stage_url: &dyn Fn(&str, Option<&str>) -> String) -> Result<Insights> {
    let combos = load_combos(con)?;
    let weak = weakness::weakness(tr, &combos);
    let learn = learning::learning(tr, &combos);
    let reach = learn.as_ref().and_then(|l| l.reach);
    Ok(Insights {
        n_combos: combos.len(),
        n_runs: combos.iter().map(|c| c.runs.len()).sum(),
        drill: drill::drill(tr, con, weak.as_ref(), stage_url, reach)?,
        priority: priority::priority(tr, &combos, stage_url),
        learning: learn,
        tod: tod::time_of_day(tr, &combos),
        stamina: stamina::stamina(tr, &combos),
        weak,
        min_weak: MIN_WEAK_RUNS,
        min_surface: MIN_SURFACE_COMBOS,
        min_learn: MIN_LEARN_RUNS,
        min_learn_at: MIN_LEARN_AT,
        min_tod: tod::MIN_TOD_RUNS,
        min_stamina: stamina::MIN_STAMINA_RUNS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_group_takes_the_largest_share() {
        assert_eq!(surface_group(None), "unknown");
        assert_eq!(surface_group(Some("")), "unknown");
        assert_eq!(surface_group(Some("79% Gravel / 13% Asphalt / 8% Dirt")), "gravel");
        assert_eq!(surface_group(Some("60% Asphalt / 40% Gravel")), "tarmac");
        assert_eq!(surface_group(Some("50% Asphalt / 50% Snow")), "tarmac", "同じ大きさは先のもの");
        assert_eq!(surface_group(Some("Snow")), "snow");
        assert_eq!(surface_group(Some("Dirt")), "gravel");
    }
}
