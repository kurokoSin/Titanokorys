//! 車種の一覧(/cars)。Python 版 webapp.py の cars_page と templates/cars.html。
//! ゲームの全車種を、クラスごとに諸元と走行回数つきで並べる。車とクラスは多対多なので、
//! 2 つのクラスに載る車は両方のクラスに出す(件数は車ごとに 1 台と数える)。

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use serde::Serialize;

use crate::i18n::Tr;
use crate::master::is_builder;
use crate::router::{Ctx, Request};
use crate::web;

/// 車 1 台(クラスごとの表の 1 行)。
#[derive(Serialize)]
struct CarRow {
    id: i64,
    name: String,
    manufacturer: Option<String>,
    year: Option<i64>,
    drivetrain: Option<String>,
    power_bhp: Option<i64>,
    engine_cc: Option<i64>,
    cylinders: Option<i64>,
    weight_kg: Option<i64>,
    content_pack: Option<String>,
    other_classes: Option<String>,
    /// Builder Vehicle(自分で組み立てる車。諸元が決まらない)
    builder: bool,
    /// 走行回数(スクショ無しは数えない)
    n: i64,
    /// 重量 ÷ 馬力(小さいほど加速が良い)
    kg_per_bhp: Option<f64>,
    q: String,
}

/// クラスごとのまとめ。
#[derive(Serialize)]
struct ClassGroup {
    cars: Vec<CarRow>,
    n: i64,
}

#[derive(Serialize)]
struct CarsPage {
    groups: Vec<(String, ClassGroup)>,
    n_cars: usize,
    n_spec: usize,
    n_driven: usize,
    n_builder: usize,
}

pub fn page(ctx: &Ctx, req: &Request) -> Result<String> {
    let con = ctx.con;

    let mut stmt = con.prepare("SELECT car_id, COUNT(*) AS n FROM runs WHERE stale = 0 AND car_id IS NOT NULL GROUP BY car_id")?;
    let n_runs: HashMap<i64, i64> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    drop(stmt);

    let mut stmt = con.prepare(
        "SELECT c.id, c.name, c.manufacturer, c.year, c.drivetrain, c.power_bhp, c.engine_cc, c.cylinders, \
         c.weight_kg, c.content_pack, cl.name AS class_name, \
         (SELECT GROUP_CONCAT(name, ' / ') FROM (SELECT cl2.name FROM car_classes cc2 JOIN classes cl2 ON cl2.id = cc2.class_id \
           WHERE cc2.car_id = c.id AND cl2.id != cl.id ORDER BY cl2.sort_order)) AS other_classes \
         FROM cars c LEFT JOIN car_classes cc ON cc.car_id = c.id LEFT JOIN classes cl ON cl.id = cc.class_id \
         ORDER BY COALESCE(cl.sort_order, 9999), c.year, c.name",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CarLine {
            id: r.get(0)?,
            name: r.get(1)?,
            manufacturer: r.get(2)?,
            year: r.get(3)?,
            drivetrain: r.get(4)?,
            power_bhp: r.get(5)?,
            engine_cc: r.get(6)?,
            cylinders: r.get(7)?,
            weight_kg: r.get(8)?,
            content_pack: r.get(9)?,
            class_name: r.get(10)?,
            other_classes: r.get(11)?,
        })
    })?;

    let mut ids = HashSet::new();
    let mut spec_ids = HashSet::new();
    let mut builder_ids = HashSet::new();
    let mut groups: Vec<(String, ClassGroup)> = Vec::new();
    for row in rows {
        let line = row?;
        ids.insert(line.id);
        if line.power_bhp.is_some_and(|p| p != 0) {
            spec_ids.insert(line.id);
        }
        let builder = is_builder(&line.name);
        if builder {
            builder_ids.insert(line.id);
        }
        let n = n_runs.get(&line.id).copied().unwrap_or(0);
        let kg_per_bhp = match (line.weight_kg, line.power_bhp) {
            (Some(w), Some(p)) if w != 0 && p != 0 => Some(w as f64 / p as f64),
            _ => None,
        };
        let year_text = line.year.map(|y| y.to_string()).unwrap_or_default();
        let q = web::search_text(&[
            line.name.as_str(),
            line.manufacturer.as_deref().unwrap_or(""),
            line.class_name.as_deref().unwrap_or(""),
            line.other_classes.as_deref().unwrap_or(""),
            line.drivetrain.as_deref().unwrap_or(""),
            line.content_pack.as_deref().unwrap_or(""),
            year_text.as_str(),
        ]);
        let class_name = line.class_name.clone().unwrap_or_else(|| Tr(ctx.lang).t("cars-class-unknown", &[]));
        let idx = match groups.iter().position(|(name, _)| *name == class_name) {
            Some(i) => i,
            None => {
                groups.push((class_name, ClassGroup { cars: Vec::new(), n: 0 }));
                groups.len() - 1
            }
        };
        let group = &mut groups[idx].1;
        group.n += n;
        group.cars.push(CarRow {
            id: line.id,
            name: line.name,
            manufacturer: line.manufacturer,
            year: line.year,
            drivetrain: line.drivetrain,
            power_bhp: line.power_bhp,
            engine_cc: line.engine_cc,
            cylinders: line.cylinders,
            weight_kg: line.weight_kg,
            content_pack: line.content_pack,
            other_classes: line.other_classes,
            builder,
            n,
            kg_per_bhp,
            q,
        });
    }
    drop(stmt);

    let page = CarsPage {
        groups,
        n_cars: ids.len(),
        n_spec: spec_ids.len(),
        n_driven: n_runs.len(),
        n_builder: builder_ids.len(),
    };
    web::render(ctx, req, "cars.html", "cars_page", &page)
}

/// 問い合わせの 1 行(クラス名が付いたもの。車が 2 クラスなら 2 行になる)。
struct CarLine {
    id: i64,
    name: String,
    manufacturer: Option<String>,
    year: Option<i64>,
    drivetrain: Option<String>,
    power_bhp: Option<i64>,
    engine_cc: Option<i64>,
    cylinders: Option<i64>,
    weight_kg: Option<i64>,
    content_pack: Option<String>,
    class_name: Option<String>,
    other_classes: Option<String>,
}
