//! 車の表(data/cars.csv)との照合。Python 版 wrc_log.py の load_car_table / lookup_car / vehicle_car_name。

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::screens::vehicle::{ordered_unique, Vehicle};
use crate::text::norm_key;

/// 表の 1 行。key は車名の照合キー(norm_key)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarEntry {
    pub key: String,
    pub class: String,
    pub car: String,
}

static STRIP_YEAR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*['‘’]\d{2}$").unwrap());
static LAST2_DIGITS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{2}$").unwrap());
static YEAR_TAIL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s(?:19|20)(\d{2})$").unwrap());

/// 表を読む(UTF-8 の BOM は無視する)。ファイルが無いときは空の表(Python 版と同じ)。
pub fn load_car_table(path: &Path) -> anyhow::Result<Vec<CarEntry>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(text.as_bytes());
    let headers = rdr.headers()?.clone();
    let car_col = headers.iter().position(|h| h == "car");
    let class_col = headers.iter().position(|h| h == "class");
    let mut out = Vec::new();
    for rec in rdr.records() {
        let rec = rec?;
        let car = car_col.and_then(|i| rec.get(i)).unwrap_or("");
        if car.is_empty() {
            continue;
        }
        let class = class_col.and_then(|i| rec.get(i)).unwrap_or("");
        out.push(CarEntry { key: norm_key(car), class: class.to_string(), car: car.to_string() });
    }
    Ok(out)
}

/// 末尾の年式表記('23 や ‘24)を外す。画面の車名に年式が出ない場合に備える。Python 版 strip_year。
pub fn strip_year(name: &str) -> String {
    STRIP_YEAR_RE.replace(name.trim(), "").into_owned()
}

/// 車名から (正式な車名, クラス) を引く。見つからなければ ("", "")。
/// 複数のクラスに属する車は 'WRC2 / Rally2' のように全部返す。
/// 正式な車名は1台に絞れたときだけ返す(画面の 'HYBRID 24' と 'HYBRID24' のような揺れをそろえる)。
pub fn lookup_car(car: &str, table: &[CarEntry]) -> (String, String) {
    if car.is_empty() || table.is_empty() {
        return (String::new(), String::new());
    }
    let key = norm_key(car);
    let mut hits: Vec<(&str, &str)> =
        table.iter().filter(|e| e.key == key).map(|e| (e.car.as_str(), e.class.as_str())).collect();
    if hits.is_empty() {
        // 年式違い(Rally1 HYBRID '23 / '24 など)を同じ車として扱う
        let key = norm_key(&strip_year(car));
        hits = table
            .iter()
            .filter(|e| {
                norm_key(&strip_year(&e.key)) == key || LAST2_DIGITS_RE.replace(&e.key, "") == key
            })
            .map(|e| (e.car.as_str(), e.class.as_str()))
            .collect();
    }
    let names = ordered_unique(hits.iter().map(|(n, _)| n.to_string()));
    let classes = ordered_unique(hits.iter().map(|(_, c)| c.to_string()));
    let name = if names.len() == 1 { names[0].clone() } else { String::new() };
    (name, classes.join(" / "))
}

/// 車名のクラス。Python 版 car_class。
pub fn car_class(car: &str, table: &[CarEntry]) -> String {
    lookup_car(car, table).1
}

/// 末尾 2 文字(文字単位。Python の year[-2:])。
fn last2(s: &str) -> String {
    let mut v: Vec<char> = s.chars().rev().take(2).collect();
    v.reverse();
    v.into_iter().collect()
}

/// 車両選択画面の読み取り結果から、cars.csv の正式な車名を引く。1台に絞れなければ "" (Python 版 vehicle_car_name)。
/// - 画面の車名にはメーカー名が無い('WRX STI NR4')ので、上の行のメーカー名を付けて引く。
/// - 年式だけ違う車('Rally1 HYBRID '23 と '24)は、上の行の年式で選ぶ。
/// - 表の名前のほうが長い車('Alpine Renault A110 1600 S' と画面の 'Alpine' + 'A110 1600 S')は、
///   メーカー名で始まり、画面の車名を含む車が1台だけなら、それにする。
pub fn vehicle_car_name(v: &Vehicle, table: &[CarEntry]) -> String {
    let year = v.year.as_deref().unwrap_or("");
    let makers: Vec<String> = if v.makers.is_empty() {
        vec![v.manufacturer.clone().unwrap_or_default()]
    } else {
        v.makers.clone()
    };
    let car_names: Vec<String> = if v.car_names.is_empty() {
        vec![v.car.clone().unwrap_or_default()]
    } else {
        v.car_names.clone()
    };
    for car in &car_names {
        if car.is_empty() {
            continue;
        }
        let mut cars = vec![car.clone()];
        // 'SUBARU Impreza 1995' はそのままの名前。'Impreza 95' の形でも引けるように '95 も足す
        let short = YEAR_TAIL_RE.replace(car, " '${1}").into_owned();
        if short != *car {
            cars.push(short);
        }
        for maker in &makers {
            for c in &cars {
                let full = format!("{maker} {c}").trim().to_string();
                let mut cands = vec![full.clone(), c.clone()];
                if !year.is_empty() {
                    cands.push(format!("{full} '{}", last2(year)));
                }
                for cand in cands {
                    let name = lookup_car(&cand, table).0;
                    if !name.is_empty() && (year.is_empty() || !name.contains('\'') || name.ends_with(&last2(year))) {
                        return name;
                    }
                }
            }
            let mk = norm_key(maker);
            let ck = norm_key(car);
            if !ck.is_empty() {
                let hits = ordered_unique(
                    table.iter().filter(|e| e.key.contains(&ck) && e.key.starts_with(&mk)).map(|e| e.car.clone()),
                );
                if hits.len() == 1 {
                    return hits[0].clone();
                }
            }
        }
    }
    String::new()
}
