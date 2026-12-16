//! 車両選択画面の読み取り(Python 版 _name_panel / parse_vehicle)。

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use super::{find_label, fcmp, in_region, NAME_REGION, SPEC_REGION};
use crate::shot::{OcrBox, Shot};

/// 車両選択画面から読んだ諸元。読めなかった項目は None(Python の dict にキーが無い)。
/// 空文字の項目は Some("") のまま(Python で '' が入るのと同じ)。
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Vehicle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub car: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drivetrain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_bhp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_cc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cylinders: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<String>,
    /// 元の解像度と縮小画像それぞれの車名(順序を保った重複除去)。
    pub car_names: Vec<String>,
    /// 同じくメーカー名。
    pub makers: Vec<String>,
}

/// 車名パネル 1 回分(_name_panel の戻り値)。
#[derive(Debug, Default)]
struct Panel {
    year: Option<String>,
    manufacturer: Option<String>,
    car: Option<String>,
    drivetrain: Option<String>,
}

/// 諸元の数字(spec_from の戻り値)。
#[derive(Debug, Default)]
struct Spec {
    power_bhp: Option<String>,
    engine_cc: Option<String>,
    weight_kg: Option<String>,
    cylinders: Option<String>,
}

static YEAR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(19|20)\d{2}").unwrap());
static NON_LATIN_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\x20-\x7E\x{C0}-\x{17E}]").unwrap());
static SPLIT_SEP_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*[|｜]\s*|\s{2,}").unwrap());
static HP_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\d{2,4})B?hp$").unwrap());
static CC_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\d{3,4})cc$").unwrap());
static KG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\d{3,4})k\w?$").unwrap());
/// Python の str.isdigit() に近い(Nd と上付き・下付きの数字)。
static DIGIT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\p{Nd}\x{B2}\x{B3}\x{B9}\x{2070}\x{2074}-\x{2079}\x{2080}-\x{2089}]+$").unwrap()
});

/// 重複を除く(先に出た順を保つ。Python の dict.fromkeys)。
pub(crate) fn ordered_unique<I: IntoIterator<Item = String>>(items: I) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in items {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

/// 左下の車名パネル: 1行目「メーカー 国旗 年式」、2行目「車名」、3行目「ミッション | 過給」。Python 版 _name_panel。
fn name_panel(panel: &[OcrBox]) -> Panel {
    let mut out = Panel::default();
    let mut sorted: Vec<&OcrBox> = panel.iter().collect();
    sorted.sort_by(|a, b| fcmp(a.cy(), b.cy()));
    let mut lines: Vec<Vec<&OcrBox>> = Vec::new();
    for b in sorted {
        match lines.last_mut() {
            Some(line) if (line[0].cy() - b.cy()).abs() < 0.012 => line.push(b),
            _ => lines.push(vec![b]),
        }
    }
    for line in &mut lines {
        line.sort_by(|a, b| fcmp(a.x0, b.x0));
    }
    if let Some(first_line) = lines.first() {
        let first = join_texts(first_line);
        out.year = Some(YEAR_RE.find(&first).map_or("", |m| m.as_str()).to_string());
        // 国旗は '米' や 'I■' と読まれる。ラテン文字以外を含む語は捨てる
        let words = YEAR_RE.replace_all(&first, "");
        let kept: Vec<&str> = words.split_whitespace().filter(|w| !NON_LATIN_RE.is_match(w)).collect();
        out.manufacturer = Some(kept.join(" "));
    }
    if let Some(line) = lines.get(1) {
        out.car = Some(join_texts(line).trim().to_string());
    }
    if let Some(line) = lines.get(2) {
        let spec = join_texts(line);
        let spec = SPLIT_SEP_RE.replace_all(&spec, " | ").trim().to_string();
        // 区切りの '|' が読めなかったとき('6-Speed Sequential Turbocharged')は、過給の前に補う
        out.drivetrain = Some(insert_turbo_separator(&spec));
    }
    out
}

/// " ".join(b.text) (Python 版の結合。前後の空白は残す)。
fn join_texts(line: &[&OcrBox]) -> String {
    line.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// Python 版 `re.sub(r"(?<=[a-z])\s+(?=(Turbo|Naturally|Supercharged))", " | ", spec)` の手書き版
/// (regex に後読み・先読みが無いため)。空白の連なりの直前が小文字 a-z で、直後が過給の語のときだけ置き換える。
fn insert_turbo_separator(spec: &str) -> String {
    const WORDS: [&str; 3] = ["Turbo", "Naturally", "Supercharged"];
    let chars: Vec<char> = spec.chars().collect();
    let mut out = String::with_capacity(spec.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() && i > 0 && chars[i - 1].is_ascii_lowercase() {
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let rest: String = chars[j..].iter().collect();
            if WORDS.iter().any(|w| rest.starts_with(w)) {
                out.push_str(" | ");
                i = j;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Python 版 py_isdigit 相当(str.isdigit)。空文字は false。
fn is_digit_text(s: &str) -> bool {
    DIGIT_RE.is_match(s)
}

/// 右側の諸元を読む(Python 版 parse_vehicle の spec 部分の 1 回分)。
fn spec_from(right: &[OcrBox]) -> Spec {
    let mut spec = Spec::default();
    for b in right {
        let t = b.text.replace(' ', "");
        if let Some(c) = HP_RE.captures(&t) {
            spec.power_bhp = Some(c[1].to_string());
        } else if let Some(c) = CC_RE.captures(&t) {
            spec.engine_cc = Some(c[1].to_string());
        } else if let Some(c) = KG_RE.captures(&t) {
            spec.weight_kg = Some(c[1].to_string());
        }
    }
    let (x0, x1, y0, y1) = (SPEC_REGION.0, SPEC_REGION.2, SPEC_REGION.1, SPEC_REGION.3);
    if let Some(cyl) = find_label(right, "CYLINDERS", x0, x1, y0, y1) {
        let below = right
            .iter()
            .find(|b| b.cy() > cyl.cy() && b.cy() - cyl.cy() < 0.04 && is_digit_text(b.text.trim()));
        if let Some(b) = below {
            spec.cylinders = Some(b.text.trim().to_string());
        }
    }
    spec
}

/// 車両選択画面を読む。Python 版 parse_vehicle。
pub fn parse_vehicle(shot: &Shot) -> Vehicle {
    let bs = &shot.boxes;
    // 車名パネルは、元の解像度で読み直した結果(name_boxes)と縮小画像の結果の両方を読む。
    // どちらの車名も car_names に入れておき、車の表と照合できたほうを使う(cars::vehicle_car_name)。
    let (nx0, ny0, nx1, ny1) = NAME_REGION;
    let small_panel: Vec<OcrBox> = bs.iter().filter(|b| in_region(b, nx0, nx1, ny0, ny1)).cloned().collect();
    let small = name_panel(&small_panel);
    let full = if shot.name_boxes.is_empty() { Panel::default() } else { name_panel(&shot.name_boxes) };

    // 空の値は full を使わず small を残す(Python の {**small, **{k: v for … if v}})
    let pick = |f: &Option<String>, s: &Option<String>| f.clone().filter(|v| !v.is_empty()).or_else(|| s.clone());
    let mut out = Vehicle {
        manufacturer: pick(&full.manufacturer, &small.manufacturer),
        year: pick(&full.year, &small.year),
        car: pick(&full.car, &small.car),
        drivetrain: pick(&full.drivetrain, &small.drivetrain),
        ..Vehicle::default()
    };
    out.car_names = ordered_unique([full.car.clone(), small.car.clone()].into_iter().flatten().filter(|n| !n.is_empty()));
    out.makers = ordered_unique(
        [full.manufacturer.clone(), small.manufacturer.clone()].into_iter().flatten().filter(|n| !n.is_empty()),
    );

    // 右側の諸元。元の解像度で読み直した結果(spec_boxes)を優先し、取れなかった項目だけ縮小画像の結果で補う
    let (x0, x1, y0, y1) = (SPEC_REGION.0, SPEC_REGION.2, SPEC_REGION.1, SPEC_REGION.3);
    let right_small: Vec<OcrBox> = bs.iter().filter(|b| in_region(b, x0, x1, y0, y1)).cloned().collect();
    let from_full = spec_from(&shot.spec_boxes);
    let from_small = spec_from(&right_small);
    out.power_bhp = from_full.power_bhp.or(from_small.power_bhp);
    out.engine_cc = from_full.engine_cc.or(from_small.engine_cc);
    out.weight_kg = from_full.weight_kg.or(from_small.weight_kg);
    out.cylinders = from_full.cylinders.or(from_small.cylinders);
    out
}

#[cfg(test)]
mod tests {
    use super::insert_turbo_separator;

    #[test]
    fn turbo_separator_is_added_only_after_lowercase_and_space() {
        assert_eq!(insert_turbo_separator("6-Speed Sequential Turbocharged"), "6-Speed Sequential | Turbocharged");
        assert_eq!(insert_turbo_separator("6-Speed Naturally Aspirated"), "6-Speed | Naturally Aspirated");
        assert_eq!(insert_turbo_separator("5-Speed H-Pattern | Turbocharged"), "5-Speed H-Pattern | Turbocharged");
        // 直前の文字が大文字なら区切らない(Python の (?<=[a-z]) と同じ)
        assert_eq!(insert_turbo_separator("SEQUENTIAL Turbo"), "SEQUENTIAL Turbo");
        // 続けて現れる語も、それぞれ区切る
        assert_eq!(insert_turbo_separator("Speed Turbo Turbo"), "Speed | Turbo | Turbo");
    }
}
