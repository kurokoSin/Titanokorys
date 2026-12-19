//! マスタ(コース・車・車の諸元)の CSV を DB に同期する(Python 版 db.sync_master と同じ動き)。
//! スクショから分かった値(標高差・詳しい路面)は消さない。標高差は stages.csv の elevation_m 列(0.2.0 から。
//! ゲームのステージ選択画面の値)があればそれを入れ、空欄や列の無い CSV(0.1.0 の形)では今の値を残す。コース一覧から消えたコースは、
//! 走行が無ければ消し、あれば in_master = 0 で残す。車も同じ。
//! 同梱の car_specs.csv は、DB で NULL の列だけを埋める(ユーザー自身の車両選択画面のスクショから
//! 後で読んだ値を優先する)。

use crate::text::norm_key;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct MasterFiles {
    pub stages: PathBuf,
    pub cars: PathBuf,
    pub car_specs: PathBuf,
}

impl MasterFiles {
    /// data フォルダ(リポジトリの data/、配布版では同梱の resources)から。
    pub fn in_dir(dir: &Path) -> Self {
        Self { stages: dir.join("stages.csv"), cars: dir.join("cars.csv"), car_specs: dir.join("car_specs.csv") }
    }
}

type Row = HashMap<String, String>;

pub(crate) fn read_csv(path: &Path) -> Result<Vec<Row>> {
    if !path.exists() {
        return Ok(vec![]);
    }
    let text = std::fs::read_to_string(path)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut rd = csv::ReaderBuilder::new().flexible(true).from_reader(text.as_bytes());
    let headers = rd.headers()?.clone();
    let mut out = vec![];
    for rec in rd.records() {
        let rec = rec?;
        out.push(headers.iter().zip(rec.iter()).map(|(h, v)| (h.to_string(), v.to_string())).collect());
    }
    Ok(out)
}

fn get<'a>(r: &'a Row, k: &str) -> Option<&'a str> {
    r.get(k).map(|s| s.as_str()).filter(|s| !s.is_empty())
}

fn num<T: std::str::FromStr>(r: &Row, k: &str) -> Option<T> {
    get(r, k).and_then(|s| s.parse().ok())
}

/// WRC / WRC2 / Junior WRC の Builder Vehicle。組み立てる車なので、決まった諸元が無い。
pub fn is_builder(name: &str) -> bool {
    name.ends_with("Builder Vehicle")
}

pub(crate) fn rally_id(con: &Connection, name: Option<&str>, country: Option<&str>, country_en: Option<&str>) -> Result<Option<i64>> {
    let Some(name) = name else { return Ok(None) };
    con.execute(
        "INSERT INTO rallies (name, country, country_en) VALUES (?1, ?2, ?3) ON CONFLICT(name) DO UPDATE \
         SET country = COALESCE(excluded.country, rallies.country), country_en = COALESCE(excluded.country_en, rallies.country_en)",
        params![name, country, country_en],
    )?;
    Ok(Some(con.query_row("SELECT id FROM rallies WHERE name = ?1", [name], |r| r.get(0))?))
}

pub(crate) fn class_id(con: &Connection, name: &str, order: i64) -> Result<i64> {
    con.execute(
        "INSERT INTO classes (name, sort_order) VALUES (?1, ?2) ON CONFLICT(name) DO UPDATE \
         SET sort_order = MIN(classes.sort_order, excluded.sort_order)",
        params![name, order],
    )?;
    Ok(con.query_row("SELECT id FROM classes WHERE name = ?1", [name], |r| r.get(0))?)
}

pub fn sync(con: &Connection, files: &MasterFiles) -> Result<()> {
    let tx = con.unchecked_transaction()?;
    let stages = read_csv(&files.stages)?;
    if !stages.is_empty() {
        tx.execute("UPDATE stages SET in_master = 0", [])?;
    }
    for r in &stages {
        let Some(name) = get(r, "stage") else { continue };
        let rid = rally_id(&tx, get(r, "rally"), get(r, "country"), get(r, "country_en"))?;
        tx.execute(
            "INSERT INTO stages (key, name, name_ja, name_ja_source, rally_id, length_km, surface, dlc, elevation_m, in_master)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1)
             ON CONFLICT(key) DO UPDATE SET name = excluded.name, name_ja = excluded.name_ja,
               name_ja_source = excluded.name_ja_source, rally_id = excluded.rally_id,
               length_km = excluded.length_km, surface = excluded.surface, dlc = excluded.dlc,
               elevation_m = COALESCE(excluded.elevation_m, stages.elevation_m), in_master = 1",
            params![norm_key(name), name, get(r, "stage_ja"), get(r, "ja_source"), rid,
                    num::<f64>(r, "length_km"), get(r, "surface"), get(r, "dlc"), num::<f64>(r, "elevation_m")],
        )?;
    }
    if !stages.is_empty() {
        tx.execute("DELETE FROM stages WHERE in_master = 0 AND id NOT IN (SELECT stage_id FROM runs)", [])?;
    }

    let cars = read_csv(&files.cars)?;
    if !cars.is_empty() {
        tx.execute("UPDATE cars SET in_master = 0", [])?;
    }
    for (order, r) in cars.iter().enumerate() {
        let (Some(name), Some(class)) = (get(r, "car"), get(r, "class")) else { continue };
        let maker = name.split_whitespace().next().unwrap_or("");
        tx.execute(
            "INSERT INTO cars (key, name, manufacturer, content_pack, in_master) VALUES (?1, ?2, ?3, ?4, 1)
             ON CONFLICT(key) DO UPDATE SET name = excluded.name, content_pack = excluded.content_pack,
               manufacturer = COALESCE(cars.manufacturer, excluded.manufacturer), in_master = 1",
            params![norm_key(name), name, maker, get(r, "content_pack")],
        )?;
        let car_id: i64 = tx.query_row("SELECT id FROM cars WHERE key = ?1", [norm_key(name)], |r| r.get(0))?;
        let cid = class_id(&tx, class, order as i64)?;
        tx.execute("INSERT OR IGNORE INTO car_classes VALUES (?1, ?2)", params![car_id, cid])?;
    }
    if !cars.is_empty() {
        tx.execute(
            "DELETE FROM cars WHERE in_master = 0 AND id NOT IN (SELECT car_id FROM runs WHERE car_id IS NOT NULL)",
            [],
        )?;
    }

    for r in read_csv(&files.car_specs)? {
        let Some(name) = get(&r, "car") else { continue };
        if is_builder(name) {
            continue;
        }
        let id: Option<i64> =
            tx.query_row("SELECT id FROM cars WHERE key = ?1", [norm_key(name)], |r| r.get(0)).optional()?;
        let Some(id) = id else { continue };
        // DB で NULL の列だけ埋める(既にある値は残す。CSV の空欄は何もしない)
        tx.execute(
            "UPDATE cars SET manufacturer = COALESCE(manufacturer, ?2), year = COALESCE(year, ?3),
               drivetrain = COALESCE(drivetrain, ?4), power_bhp = COALESCE(power_bhp, ?5),
               engine_cc = COALESCE(engine_cc, ?6), cylinders = COALESCE(cylinders, ?7),
               weight_kg = COALESCE(weight_kg, ?8) WHERE id = ?1",
            params![id, get(&r, "manufacturer"), num::<i64>(&r, "year"), get(&r, "drivetrain"),
                    num::<i64>(&r, "power_bhp"), num::<i64>(&r, "engine_cc"), num::<i64>(&r, "cylinders"),
                    num::<i64>(&r, "weight_kg")],
        )?;
    }
    tx.commit()?;
    Ok(())
}
