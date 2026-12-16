//! ステージ別の一覧(/)。Python 版 webapp.py の stages_page と templates/stages.html。
//! ステージのグラフへの入口。ラリーごとに並べ、ラリー名は画面の目次になる。

use std::collections::HashMap;

use anyhow::Result;
use serde::Serialize;

use crate::i18n::Tr;
use crate::router::{Ctx, Request};
use crate::web;

/// (車, 自己ベスト秒)。全部リタイアの車だけなら秒は None(画面では空)。
type CarBest = (Option<String>, Option<f64>);

/// 1 ステージの行。best は一番速い車の (車, 自己ベスト秒)。
#[derive(Serialize)]
struct StageRow {
    stage: String,
    stage_ja: Option<String>,
    distance_km: Option<f64>,
    n: i64,
    total: Option<f64>,
    last: Option<String>,
    best: Option<CarBest>,
    q: String,
}

/// ラリーごとのまとめ。
#[derive(Serialize)]
struct RallyGroup {
    country: Option<String>,
    stages: Vec<StageRow>,
    n: i64,
    total: f64,
}

#[derive(Serialize)]
struct StagesPage {
    groups: Vec<(String, RallyGroup)>,
}

pub fn page(ctx: &Ctx, req: &Request) -> Result<String> {
    let con = ctx.con;

    // 自己ベストの車: ステージごとに、タイムの速い順(同じ速さなら先に並んだ順)
    let mut best_by_stage: HashMap<String, Vec<CarBest>> = HashMap::new();
    for ((stage, car), best) in web::best_times(con)? {
        best_by_stage.entry(stage).or_default().push((car, best));
    }

    let mut stmt = con.prepare(
        "SELECT rally, country, stage, stage_ja, distance_km, COUNT(*) AS n, SUM(time_sec) AS total, MAX(taken_at) AS last, country_en \
         FROM v_runs WHERE stale = 0 GROUP BY stage_id ORDER BY rally, stage",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, Option<String>>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<f64>>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, Option<f64>>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, Option<String>>(8)?,
        ))
    })?;

    let mut groups: Vec<(String, RallyGroup)> = Vec::new();
    for row in rows {
        let (rally, country, stage, stage_ja, distance_km, n, total, last, country_en) = row?;
        let country = super::country_name(Tr(ctx.lang), country.clone(), country_en.clone());
        let rally_name = rally.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| Tr(ctx.lang).t("rally-unknown", &[]));
        let mut cars = best_by_stage.get(&stage).cloned().unwrap_or_default();
        // 速い順(同じ速さなら先に並んだ順)。秒が None(全部リタイア)の車は最後
        cars.sort_by(|a, b| match (a.1, b.1) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
        let q = web::search_text(&[
            stage.as_str(),
            stage_ja.as_deref().unwrap_or(""),
            rally.as_deref().unwrap_or(""),
            country.as_deref().unwrap_or(""),
            country_en.as_deref().unwrap_or(""),
        ]);
        let best = cars.into_iter().next();
        let idx = match groups.iter().position(|(name, _)| *name == rally_name) {
            Some(i) => i,
            None => {
                // ラリーの国は、そのラリーで最初に出てきた行のもの(Python 版と同じ)
                groups.push((rally_name, RallyGroup { country, stages: Vec::new(), n: 0, total: 0.0 }));
                groups.len() - 1
            }
        };
        let group = &mut groups[idx].1;
        group.n += n;
        group.total += total.unwrap_or(0.0);
        group.stages.push(StageRow { stage, stage_ja, distance_km, n, total, last, best, q });
    }
    drop(stmt);

    web::render(ctx, req, "stages.html", "stages_page", &StagesPage { groups })
}
