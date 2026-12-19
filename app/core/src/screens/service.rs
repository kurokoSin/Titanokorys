//! サービスエリア画面とローディング画面の読み取り(Python 版 parse_service / parse_loading)。

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use super::{fcmp, in_region, py_round2};
use crate::shot::{OcrBox, Shot};

/// サービスエリア画面の左のステージ情報。ローディング画面の 'Rally …' は build_runs で足す(rally)。
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Service {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    pub surface: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance_km: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elevation_m: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rally: Option<String>,
    /// 地図の右上の天気アイコンから決めた天気(icons::weather)。Python 版には無い。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<String>,
    /// 路面の円グラフの中のアイコンから決めた路面のコンディション(icons::condition)。Python 版には無い。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
}

static PCT_START_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{1,3}\s*%").unwrap());
static PCT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)\s*%\s*").unwrap());
static KM_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\d+(?:\.\d+)?)km$").unwrap());
static M_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\d+(?:\.\d+)?)m$").unwrap());
static RALLY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^RALLY$").unwrap());

/// サービスエリア画面を読む。Python 版 parse_service。
pub fn parse_service(shot: &Shot) -> Service {
    // 左のステージ情報パネル
    let bs: Vec<&OcrBox> = shot.boxes.iter().filter(|b| in_region(b, 0.04, 0.27, 0.15, 0.85)).collect();
    let mut out = Service::default();

    let mut name: Vec<&OcrBox> = bs.iter().copied().filter(|b| b.cy() < 0.26).collect();
    if !name.is_empty() {
        // 長い名前は2行に折り返される('La Bollène-Vésubie -' / 'Col de Turini')。上の行から順につなぐ
        name.sort_by(|a, b| fcmp(py_round2(a.cy()), py_round2(b.cy())).then(fcmp(a.x0, b.x0)));
        let joined = name.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join(" ");
        out.stage = Some(joined.trim().to_string());
    }

    let mut by_y = bs.clone();
    by_y.sort_by(|a, b| fcmp(a.cy(), b.cy()));
    let surf: Vec<&str> = by_y
        .iter()
        .map(|b| b.text.trim())
        .filter(|t| PCT_START_RE.is_match(t))
        .collect();
    out.surface = surf
        .iter()
        .map(|s| PCT_RE.replace_all(s, "${1}% ").into_owned())
        .collect::<Vec<_>>()
        .join(" / ");

    for b in &bs {
        let t = b.text.replace(' ', "");
        if let Some(c) = KM_RE.captures(&t) {
            out.distance_km = Some(c[1].to_string());
        } else if let Some(c) = M_RE.captures(&t) {
            out.elevation_m = Some(c[1].to_string());
        }
    }
    out.weather = crate::icons::weather(&shot.weather_icon).map(str::to_string);
    out.condition = crate::icons::condition(&shot.condition_icon).map(str::to_string);
    out
}

/// ローディング画面の 'RALLY' の次の行(ラリー名)。Python 版 parse_loading の 'rally' の値。
/// 読めなければ None。
pub fn parse_loading(shot: &Shot) -> Option<String> {
    let mut logo: Vec<&OcrBox> = shot.boxes.iter().filter(|b| in_region(b, 0.0, 0.3, 0.0, 0.2)).collect();
    logo.sort_by(|a, b| fcmp(a.cy(), b.cy()));
    for (i, b) in logo.iter().enumerate() {
        if RALLY_RE.is_match(b.text.trim()) && i + 1 < logo.len() {
            return Some(format!("Rally {}", py_title(logo[i + 1].text.trim())));
        }
    }
    None
}

/// Python の str.title() と同じ(文字の後に続く英字は小文字、それ以外の後の英字は大文字)。
pub(crate) fn py_title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_cased = false;
    for c in s.chars() {
        if prev_cased {
            out.extend(c.to_lowercase());
        } else {
            out.extend(c.to_uppercase());
        }
        prev_cased = c.is_lowercase() || c.is_uppercase();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::py_title;

    #[test]
    fn title_matches_python_str_title() {
        assert_eq!(py_title("NEW ZEALAND"), "New Zealand");
        assert_eq!(py_title("s.africa"), "S.Africa");
        assert_eq!(py_title("SPAIN"), "Spain");
        assert_eq!(py_title("ROMANIA-BULGARIA"), "Romania-Bulgaria");
    }
}
