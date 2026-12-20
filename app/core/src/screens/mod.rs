//! 画面の判定と、画面に共通する部品(Python 版 wrc_log.py「画面の解析」)。
//! 車両選択・サービスエリア・ローディングは vehicle / service、結果画面は results。

pub mod results;
pub mod service;
pub mod stages;
pub mod vehicle;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use regex::Regex;
use serde::Serialize;

use crate::shot::{OcrBox, Shot};

/// 車両選択画面の右側の諸元の領域(x0, y0, x1, y1。0〜1)。
pub const SPEC_REGION: (f64, f64, f64, f64) = (0.75, 0.30, 1.0, 0.70);
/// 車両選択画面の左下の車名パネルの領域(x0, y0, x1, y1。0〜1)。
pub const NAME_REGION: (f64, f64, f64, f64) = (0.12, 0.64, 0.45, 0.77);

static TIME_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[+-]?\d{1,2}:\d{2}\.\d{3}").unwrap());
static RALLY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^RALLY$").unwrap());

/// 画面の種類(Python 版 classify の戻り値と同じ名前)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Vehicle,
    Service,
    Loading,
    /// Clubs / QUICK PLAY の STAGES 画面(ステージのカードが並ぶ。天気・路面のコンディション・Time of Day)。
    Stages,
    Standings,
    Splits,
    ResultsOther,
    Other,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Vehicle => "vehicle",
            Kind::Service => "service",
            Kind::Loading => "loading",
            Kind::Stages => "stages",
            Kind::Standings => "standings",
            Kind::Splits => "splits",
            Kind::ResultsOther => "results_other",
            Kind::Other => "other",
        }
    }
}

impl Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

/// 浮動小数の比較(NaN は来ない前提)。Python の `<` と同じ順序。
pub(crate) fn fcmp(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

/// Python の `round(x, 2)`。Rust の `{:.2}` も正確な値の偶数丸めなので、同じ値になる。
pub(crate) fn py_round2(x: f64) -> f64 {
    format!("{x:.2}").parse().unwrap_or(x)
}

/// 領域の中か(箱の中心で判定)。Python 版 in_region。
pub fn in_region(b: &OcrBox, x0: f64, x1: f64, y0: f64, y1: f64) -> bool {
    x0 <= b.cx() && b.cx() <= x1 && y0 <= b.cy() && b.cy() <= y1
}

/// 箱を読み順(y を 0.01 刻み、同じ行は左から)に並べて文字をつなぐ。Python 版 texts。
pub fn texts(boxes: &[OcrBox]) -> String {
    let mut v: Vec<&OcrBox> = boxes.iter().collect();
    v.sort_by(|a, b| fcmp(py_round2(a.cy()), py_round2(b.cy())).then(fcmp(a.x0, b.x0)));
    v.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// OCR の読み違い('O' → '0'、空白の除去)を直す。Python 版 norm_time。
pub fn norm_time(s: &str) -> String {
    s.replace(['O', 'o'], "0").replace(' ', "")
}

/// 文字列の中のタイム('05:25.566' など)を全部。Python 版 find_times。
pub fn find_times(s: &str) -> Vec<String> {
    TIME_RE.find_iter(&norm_time(s)).map(|m| m.as_str().to_string()).collect()
}

/// リタイアの表記('DNF')か。OCR が 'DNF.' や 'D N F' と読んでも拾う。Python 版 is_dnf。
pub fn is_dnf(s: &str) -> bool {
    s.to_uppercase().chars().filter(|c| c.is_ascii_uppercase()).collect::<String>() == "DNF"
}

/// '+00:21.877' などを秒に。読めなければ None。Python 版 time_to_sec。
/// 数字は ASCII の 0〜9 だけを読む(OCR の結果は ASCII で、全角の数字は読めなくてよい)。
pub fn time_to_sec(t: &str) -> Option<f64> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([+-]?)([0-9]{1,2}):([0-9]{2})\.([0-9]{3})$").unwrap());
    let c = RE.captures(t)?;
    let sign = if &c[1] == "-" { -1.0 } else { 1.0 };
    let m: f64 = c[2].parse().ok()?;
    let s: f64 = c[3].parse().ok()?;
    let ms: f64 = c[4].parse().ok()?;
    Some(sign * (m * 60.0 + s + ms / 1000.0))
}

/// 秒を 'mm:ss.mmm'(負なら先頭に '-')に。Python 版 sec_to_time。
pub fn sec_to_time(sec: f64) -> String {
    let sign = if sec < 0.0 { "-" } else { "" };
    let ms = (sec.abs() * 1000.0).round_ties_even() as i64;
    format!("{sign}{:02}:{:02}.{:03}", ms / 60000, ms / 1000 % 60, ms % 1000)
}

/// 正規表現で文字列を探す(Python 版 find_label の `re.I` + `fullmatch`)。
/// 箱の文字(前後の空白を除く)が pattern に全体一致し、領域の中にある最初の箱。
pub fn find_label<'a>(boxes: &'a [OcrBox], pattern: &str, x0: f64, x1: f64, y0: f64, y1: f64) -> Option<&'a OcrBox> {
    let rx = label_regex(pattern);
    boxes.iter().find(|b| rx.is_match(b.text.trim()) && in_region(b, x0, x1, y0, y1))
}

/// find_label の正規表現。同じ pattern は一度だけコンパイルする(結果画面は SPLIT 1〜40 を毎回探すため)。
fn label_regex(pattern: &str) -> Regex {
    static CACHE: LazyLock<Mutex<HashMap<String, Regex>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .entry(pattern.to_string())
        .or_insert_with(|| Regex::new(&format!("(?i)^(?:{pattern})$")).expect("固定の正規表現"))
        .clone()
}

/// 左上の見出し。(モード, 画面名) 例: ('TIME TRIAL', 'TIME TRIAL RESULTS')。Python 版 header。
pub fn header(shot: &Shot) -> (String, String) {
    header_of(&shot.boxes)
}

/// header の本体。OCR の箱だけで判定できるように分けてある(ocr::quick_header)。
pub fn header_of(boxes: &[OcrBox]) -> (String, String) {
    let mut top: Vec<&OcrBox> = boxes.iter().filter(|b| in_region(b, 0.0, 0.35, 0.0, 0.10)).collect();
    top.sort_by(|a, b| fcmp(a.cy(), b.cy()));
    let Some(last) = top.last() else {
        return (String::new(), String::new());
    };
    let title = last.text.trim().to_string();
    let mode = if top.len() >= 2 { top[0].text.trim().to_string() } else { String::new() };
    (mode, title)
}

/// 画面の種類を判定する。Python 版 classify。
pub fn classify(shot: &Shot) -> Kind {
    classify_boxes(&shot.boxes)
}

/// 見出しの画面名の行: header_of の画面名と同じ行(中心の高さの差 0.02 まで)の箱を、左から順につなぐ。
/// 背景の光が重なると、1 行の見出しが 2 つの箱に分かれることがある(「SERVICE」と「ARLA」)。
fn title_line(boxes: &[OcrBox]) -> String {
    let top: Vec<&OcrBox> = boxes.iter().filter(|b| in_region(b, 0.0, 0.35, 0.0, 0.10)).collect();
    let Some(last) = top.iter().copied().max_by(|a, b| fcmp(a.cy(), b.cy())) else {
        return String::new();
    };
    let mut line: Vec<&OcrBox> = top.into_iter().filter(|b| (b.cy() - last.cy()).abs() <= 0.02).collect();
    line.sort_by(|a, b| fcmp(a.x0, b.x0));
    line.iter().map(|b| b.text.trim()).collect::<Vec<_>>().join(" ")
}

/// classify の本体。OCR の箱(画面全体、または見出しの部分だけ)から判定する。
pub fn classify_boxes(boxes: &[OcrBox]) -> Kind {
    let (_, title) = header_of(boxes);
    let t = title.to_uppercase();
    let line = title_line(boxes).to_uppercase();
    if t.contains("VEHICLE SELECT") {
        return Kind::Vehicle;
    }
    // 光が重なって「SERVICE ARLA」と読まれることがある(PC の画面を撮ったもの)。「SERVICE」で始まればサービスエリア
    if t.contains("SERVICE AREA") || line.starts_with("SERVICE ") || line == "SERVICE" {
        return Kind::Service;
    }
    // Clubs / QUICK PLAY のイベントのステージ一覧。Time Trial の「STAGE SELECT」(天気も時間帯も無い)は入れない
    if t == "STAGES" {
        return Kind::Stages;
    }
    // TIME TRIAL などは「... RESULTS」、Club モードは「LEADERBOARD」(世界中のプレイヤーと並ぶ順位表)
    if t.contains("RESULT") || t.contains("LEADERBOARD") {
        // 区間が多いコースは「SPLITS 5-8」のようにタブが分かれる。どの SPLIT n の列があってもスプリット画面
        if find_label(boxes, r"SPLIT\s*\d{1,2}", 0.0, 1.0, 0.25, 0.36).is_some() {
            return Kind::Splits;
        }
        if find_label(boxes, r"TIME", 0.0, 1.0, 0.25, 0.36).is_some() {
            return Kind::Standings;
        }
        return Kind::ResultsOther;
    }
    if boxes.iter().any(|b| in_region(b, 0.0, 0.3, 0.0, 0.2) && RALLY_RE.is_match(b.text.trim())) {
        return Kind::Loading;
    }
    Kind::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(text: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> OcrBox {
        OcrBox { text: text.into(), x0, y0, x1, y1, score: 0.9 }
    }

    #[test]
    fn a_service_heading_split_by_glare_is_still_the_service_area() {
        // PC の画面を撮った画像で、見出しが「SERVICE」と「ARLA」の 2 つの箱に分かれた(見出しの部分だけを読んだとき)
        let split = [bx("RIAL", 0.092, 0.038, 0.126, 0.070), bx("SERVICE", 0.047, 0.061, 0.142, 0.113), bx("ARLA", 0.133, 0.074, 0.185, 0.110)];
        assert_eq!(classify_boxes(&split), Kind::Service);
        // 1 つの箱で「SERVICE ARLA」と読まれたとき(画面全体を読んだとき)
        assert_eq!(classify_boxes(&[bx("SERVICE ARLA", 0.047, 0.061, 0.185, 0.113)]), Kind::Service);
        // 「SERVICES」のような別の語は入れない
        assert_eq!(classify_boxes(&[bx("SERVICES", 0.047, 0.061, 0.185, 0.113)]), Kind::Other);
    }

    #[test]
    fn times_round_trip_like_python() {
        assert_eq!(sec_to_time(325.566), "05:25.566");
        assert_eq!(sec_to_time(-28.906), "-00:28.906");
        assert_eq!(sec_to_time(0.0005), "00:00.000"); // 0.5 ms は偶数丸めで 0
        assert_eq!(sec_to_time(0.0015), "00:00.002"); // 1.5 ms は偶数丸めで 2
        assert_eq!(sec_to_time(3599.9996), "60:00.000");
        assert_eq!(time_to_sec("+00:21.877"), Some(21.877));
        assert_eq!(time_to_sec("-00:28.906"), Some(-28.906));
        assert_eq!(time_to_sec("05:25.566"), Some(325.566));
        assert_eq!(time_to_sec("1:02.003"), Some(62.003));
        assert_eq!(time_to_sec("DNF"), None);
        assert_eq!(time_to_sec(""), None);
    }

    #[test]
    fn times_are_found_after_fixing_ocr_letters() {
        assert_eq!(find_times("O5:2O.566 +00:21.877 1:02.003"), vec!["05:20.566", "+00:21.877", "1:02.003"]);
        assert_eq!(find_times("DNF"), Vec::<String>::new());
    }

    #[test]
    fn dnf_is_read_loosely_like_python() {
        assert!(is_dnf("D.N.F."));
        assert!(is_dnf("dnf"));
        assert!(!is_dnf("DN"));
    }

    #[test]
    fn round2_is_python_round() {
        assert_eq!(py_round2(0.125), 0.12);
        assert_eq!(py_round2(0.375), 0.38);
        assert_eq!(py_round2(0.0125), 0.01);
        assert_eq!(py_round2(0.9949999999999999), 0.99);
    }
}
