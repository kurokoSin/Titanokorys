//! 走行一覧(/)。Python 版 webapp.py の index と templates/index.html。
//! 検索欄で打つたびに同じ URL を取り直して結果の部分だけを入れ替える(ページの script)。その取り直しも、ここの同じ関数で描く。

use std::collections::HashMap;

use anyhow::Result;
use rusqlite::{params_from_iter, Connection};
use serde::Serialize;

use crate::runs::check_text;
use crate::i18n::Tr;
use crate::router::{Ctx, Request};
use crate::web::{self, arg, StageCarKey};

/// 件数の指定(limit)の大きさの上限。これより大きい値は、ここまでに縮める(負の値は「末尾から」の意味で、同じ大きさ)。
const LIMIT_MAX: i64 = 1_000_000;

/// ラリーごとのステージの選択肢(ラリー名 → (ステージ名, 日本語名))。並びは最初に出てきた順。
type StageGroups = Vec<(String, Vec<(String, Option<String>)>)>;

/// 絞り込みの値(選べない値は空にしてある)。
#[derive(Serialize)]
struct Filters {
    rally: String,
    stage: String,
    car_class: String,
    car: String,
}

/// 絞り込みの選択肢(記録のある値だけ)。
#[derive(Serialize)]
struct Options {
    rally: Vec<String>,
    car_class: Vec<String>,
    car: Vec<String>,
}

#[derive(Serialize)]
struct StageInfo {
    stage_ja: Option<String>,
}

/// 自己ベストを更新した走行(要約の大きな数字に使う)。
#[derive(Serialize)]
pub struct PbUpdate {
    pub id: i64,
    pub taken_at: String,
    pub stage: String,
    pub stage_ja: Option<String>,
    pub car: Option<String>,
    pub time_sec: f64,
    pub gain: f64,
}

#[derive(Serialize)]
struct Summary {
    runs: i64,
    total_sec: f64,
    retired: i64,
    stages: i64,
    last: Option<String>,
    pb: Option<PbUpdate>,
}

/// 一覧の 1 行。Python 版の index で、テンプレートが見る値(best と counts は n と delta にまとめた)。
#[derive(Serialize)]
struct RunRow {
    id: i64,
    taken_at: String,
    mode: Option<String>,
    rally: Option<String>,
    stage: String,
    stage_ja: Option<String>,
    car: Option<String>,
    car_class: Option<String>,
    time: Option<String>,
    penalty: Option<String>,
    retired: bool,
    stale: bool,
    check: Option<String>,
    memo: String,
    /// 同じステージ・同じ車の走行回数(スクショ無しは数えない。無ければ 1)
    n: i64,
    /// 同じステージ・同じ車の自己ベストとの差(秒)。どちらも無ければ None
    delta: Option<f64>,
}

#[derive(Serialize)]
struct IndexPage {
    summary: Summary,
    f: Filters,
    has_filter: bool,
    q: String,
    options: Options,
    stage_groups: StageGroups,
    stage_info: Option<StageInfo>,
    runs: Vec<RunRow>,
    n_runs: i64,
    limit: i64,
    total: i64,
    more_url: String,
}

/// 絞り込みの検索で読む 1 行(検索の語と一覧の表示に使う列)。
struct Loaded {
    id: i64,
    taken_at: String,
    mode: Option<String>,
    rally: Option<String>,
    country: Option<String>,
    /// 国の英語の名前(検索にだけ使う)
    country_en: Option<String>,
    stage: String,
    stage_ja: Option<String>,
    car: Option<String>,
    car_class: Option<String>,
    weather: Option<String>,
    time: Option<String>,
    time_sec: Option<f64>,
    penalty: Option<String>,
    retired: bool,
    stale: bool,
    check: Option<String>,
    memo: Option<String>,
}

pub fn page(ctx: &Ctx, req: &Request) -> Result<String> {
    let con = ctx.con;
    let mut f = Filters {
        rally: arg(req, "rally"),
        stage: arg(req, "stage"),
        car_class: arg(req, "car_class"),
        car: arg(req, "car"),
    };

    // ステージの選択肢は、ラリーを選んでいればそのラリーのステージだけ(記録のあるもの)
    let rally_cond = if f.rally.is_empty() { String::new() } else { " AND rally = ?".to_string() };
    let rally_params = if f.rally.is_empty() { vec![] } else { vec![f.rally.clone()] };
    let stage_options = query_strings(
        con,
        &format!("SELECT DISTINCT stage FROM v_runs WHERE stage IS NOT NULL{rally_cond} ORDER BY stage"),
        &rally_params,
    )?;
    // 選択肢はラリーごとにまとめ、日本語名も添える(90 を超えるステージを 1 列に並べない)
    let mut stage_groups: StageGroups = Vec::new();
    let mut stmt = con.prepare(&format!(
        "SELECT DISTINCT rally, stage, stage_ja FROM v_runs WHERE stage IS NOT NULL{rally_cond} ORDER BY rally, stage"
    ))?;
    let rows = stmt.query_map(params_from_iter(rally_params.iter()), |r| {
        Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?))
    })?;
    for row in rows {
        let (rally, stage, stage_ja) = row?;
        let name = rally.filter(|s| !s.is_empty()).unwrap_or_else(|| Tr(ctx.lang).t("rally-unknown", &[]));
        push_group(&mut stage_groups, name, (stage, stage_ja));
    }
    drop(stmt);
    // ラリーを変えて、前のステージがそのラリーに無ければ外す
    if !f.stage.is_empty() && !stage_options.contains(&f.stage) {
        f.stage.clear();
    }

    // 車種の選択肢も同じく、クラスを選んでいればそのクラスの車だけ(車とクラスは多対多)
    let class_cond = if f.car_class.is_empty() {
        String::new()
    } else {
        " AND v.car_id IN (SELECT cc.car_id FROM car_classes cc JOIN classes c ON c.id = cc.class_id WHERE c.name = ?)"
            .to_string()
    };
    let class_params = if f.car_class.is_empty() { vec![] } else { vec![f.car_class.clone()] };
    let car_options = query_strings(
        con,
        &format!("SELECT DISTINCT v.car FROM v_runs v WHERE v.car IS NOT NULL{class_cond} ORDER BY v.car"),
        &class_params,
    )?;
    if !f.car.is_empty() && !car_options.contains(&f.car) {
        f.car.clear();
    }
    let options = Options {
        rally: query_strings(con, "SELECT DISTINCT rally FROM v_runs WHERE rally IS NOT NULL AND rally != '' ORDER BY rally", &[])?,
        car_class: query_strings(
            con,
            "SELECT DISTINCT c.name FROM classes c JOIN car_classes cc ON cc.class_id = c.id \
             JOIN runs r ON r.car_id = cc.car_id ORDER BY c.sort_order",
            &[],
        )?,
        car: car_options,
    };
    let has_filter = [&f.rally, &f.stage, &f.car_class, &f.car].iter().any(|v| !v.is_empty());

    // 絞り込み(列名は上の固定の 4 つだけ。値はすべて ? で渡す)
    let mut conds = vec!["1=1".to_string()];
    let mut params: Vec<String> = Vec::new();
    for (key, value) in [("rally", &f.rally), ("stage", &f.stage), ("car_class", &f.car_class), ("car", &f.car)] {
        if value.is_empty() {
            continue;
        }
        if key == "car_class" {
            conds.push(
                "car_id IN (SELECT cc.car_id FROM car_classes cc JOIN classes c ON c.id = cc.class_id WHERE c.name = ?)"
                    .to_string(),
            );
        } else {
            conds.push(format!("{key} = ?"));
        }
        params.push(value.clone());
    }
    let sql = format!(
        "SELECT id, taken_at, mode, rally, country, stage, stage_ja, car, car_class, weather, time, time_sec, penalty, \
         retired, stale, \"check\", memo, country_en FROM v_runs WHERE {} ORDER BY taken_at DESC",
        conds.join(" AND ")
    );
    let mut stmt = con.prepare(&sql)?;
    let loaded: Vec<Loaded> = stmt
        .query_map(params_from_iter(params.iter()), |r| {
            Ok(Loaded {
                id: r.get(0)?,
                taken_at: r.get(1)?,
                mode: r.get(2)?,
                rally: r.get(3)?,
                country: r.get(4)?,
                country_en: r.get("country_en")?,
                stage: r.get(5)?,
                stage_ja: r.get(6)?,
                car: r.get(7)?,
                car_class: r.get(8)?,
                weather: r.get(9)?,
                time: r.get(10)?,
                time_sec: r.get(11)?,
                penalty: r.get(12)?,
                retired: r.get::<_, i64>(13)? != 0,
                stale: r.get::<_, i64>(14)? != 0,
                check: r.get::<_, Option<String>>(15)?.map(|c| check_text(Tr(ctx.lang), &c)),
                memo: r.get(16)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    drop(stmt);

    // 名前で探す(ステージ・日本語名・ラリー・国・車・クラス・モード・天候・メモ)。語をすべて含む走行だけ残す
    let q = arg(req, "q").trim().to_string();
    let words: Vec<String> = web::search_text(&[q.as_str()]).split_whitespace().map(String::from).collect();
    let loaded: Vec<Loaded> = if words.is_empty() {
        loaded
    } else {
        loaded
            .into_iter()
            .filter(|r| {
                let hay = web::search_text(&[
                    r.stage.as_str(),
                    r.stage_ja.as_deref().unwrap_or(""),
                    r.rally.as_deref().unwrap_or(""),
                    r.country.as_deref().unwrap_or(""),
                    r.country_en.as_deref().unwrap_or(""),
                    r.car.as_deref().unwrap_or(""),
                    r.car_class.as_deref().unwrap_or(""),
                    r.mode.as_deref().unwrap_or(""),
                    r.weather.as_deref().unwrap_or(""),
                    r.memo.as_deref().unwrap_or(""),
                ]);
                words.iter().all(|w| hay.contains(w.as_str()))
            })
            .collect()
    };

    // 最初は新しい 50 件だけ(段階的に開く)。0 と読めない値は 50。大きすぎる値は上限に縮める
    let limit = arg_int(req, "limit").map(|v| v.clamp(-LIMIT_MAX, LIMIT_MAX)).filter(|v| *v != 0).unwrap_or(50);
    let n_runs = loaded.len() as i64;
    let take = if limit >= 0 { (limit as usize).min(loaded.len()) } else { loaded.len().saturating_sub(limit.unsigned_abs() as usize) };

    let best: HashMap<StageCarKey, Option<f64>> = web::best_times(con)?.into_iter().collect();
    let counts = web::run_counts(con)?;
    let runs: Vec<RunRow> = loaded
        .into_iter()
        .take(take)
        .map(|r| {
            let key: StageCarKey = (r.stage.clone(), r.car.clone());
            let b = best.get(&key).copied().flatten();
            let delta = match (b, r.time_sec) {
                (Some(b), Some(t)) => Some(t - b),
                _ => None,
            };
            RunRow {
                id: r.id,
                taken_at: r.taken_at,
                mode: r.mode,
                rally: r.rally,
                stage: r.stage,
                stage_ja: r.stage_ja,
                car: r.car,
                car_class: r.car_class,
                time: r.time,
                penalty: r.penalty,
                retired: r.retired,
                stale: r.stale,
                check: r.check,
                memo: r.memo.unwrap_or_default(),
                n: counts.get(&key).copied().unwrap_or(1),
                delta,
            }
        })
        .collect();

    let total: i64 = con.query_row("SELECT COUNT(*) FROM runs", [], |r| r.get(0))?;
    let total_sec_ms: Option<i64> = con.query_row("SELECT SUM(time_ms) FROM runs WHERE retired = 0", [], |r| r.get(0))?;
    let summary = Summary {
        runs: total,
        total_sec: total_sec_ms.unwrap_or(0) as f64 / 1000.0,
        retired: con.query_row("SELECT COUNT(*) FROM runs WHERE retired = 1", [], |r| r.get(0))?,
        stages: con.query_row("SELECT COUNT(DISTINCT stage_id) FROM runs", [], |r| r.get(0))?,
        last: con.query_row("SELECT MAX(taken_at) FROM runs WHERE taken_at NOT LIKE '0000%'", [], |r| r.get(0))?,
        pb: pb_updates(con)?.into_iter().next(),
    };

    let stage_info = if f.stage.is_empty() {
        None
    } else {
        // 集計の 1 行(COUNT(*) を付けて、Python 版と同じく必ず 1 行返す)
        let stage_ja: Option<String> =
            con.query_row("SELECT stage_ja, COUNT(*) FROM v_runs WHERE stage = ?1", [&f.stage], |r| r.get(0))?;
        Some(StageInfo { stage_ja })
    };

    // 「さらに 50 件」の URL: いまの絞り込みを残し、limit だけ増やす(同じ名前は最初の値。順番は保つ)
    let mut more: Vec<(String, String)> = Vec::new();
    for (k, v) in &req.query {
        if !more.iter().any(|(mk, _)| mk == k) {
            more.push((k.clone(), v.clone()));
        }
    }
    let next_limit = limit.saturating_add(50).min(LIMIT_MAX).to_string();
    match more.iter_mut().find(|(k, _)| k == "limit") {
        Some(entry) => entry.1 = next_limit,
        None => more.push(("limit".to_string(), next_limit)),
    }

    let page = IndexPage {
        summary,
        f,
        has_filter,
        q,
        options,
        stage_groups,
        stage_info,
        runs,
        n_runs,
        limit,
        total,
        more_url: web::index_url(&more),
    };
    web::render(ctx, req, "index.html", "index", &page)
}

/// 同じ名前の組に足す(無ければ作る)。並びは最初に出てきた順(Python 版の dict と同じ)。
fn push_group<T>(groups: &mut Vec<(String, Vec<T>)>, name: String, item: T) {
    match groups.iter_mut().find(|(n, _)| *n == name) {
        Some((_, items)) => items.push(item),
        None => groups.push((name, vec![item])),
    }
}

/// 整数の引数(Python の request.args.get(k, type=int))。読めなければ None。
fn arg_int(req: &Request, key: &str) -> Option<i64> {
    req.query.iter().find(|(k, _)| k == key).and_then(|(_, v)| v.trim().parse().ok())
}

/// 1 列の文字列の問い合わせ。
fn query_strings(con: &Connection, sql: &str, params: &[String]) -> Result<Vec<String>> {
    let mut stmt = con.prepare(sql)?;
    let rows = stmt.query_map(params_from_iter(params.iter()), |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// 自己ベストを更新した走行(同じステージ・同じ車で、それまでの最速より速かったもの)を新しい順に。
pub fn pb_updates(con: &Connection) -> Result<Vec<PbUpdate>> {
    let mut stmt = con.prepare(
        "SELECT id, taken_at, stage, stage_ja, car, time_sec FROM v_runs WHERE stale = 0 AND time_sec IS NOT NULL \
         ORDER BY taken_at, id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, f64>(5)?))
    })?;
    let mut best: HashMap<StageCarKey, f64> = HashMap::new();
    let mut out = Vec::new();
    for row in rows {
        let (id, taken_at, stage, stage_ja, car, time_sec) = row?;
        let key: StageCarKey = (stage.clone(), car.clone());
        if let Some(&b) = best.get(&key) {
            if time_sec < b - 0.0005 {
                out.push(PbUpdate { id, taken_at, stage, stage_ja, car, time_sec, gain: b - time_sec });
            }
        }
        let e = best.entry(key).or_insert(1e9);
        *e = e.min(time_sec);
    }
    out.reverse();
    Ok(out)
}
