//! 結果画面(STANDINGS / SPLITS)の読み取り(Python 版 band_words / split_title / is_highlighted / parse_results)。

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use super::{classify, find_label, find_times, fcmp, header, in_region, is_dnf, Kind};
use crate::shot::{OcrBox, Shot};
use crate::text::norm_key;

/// スプリット画面の列見出し('SPLIT 1' … 'SPLIT 40')を探す上限。Python 版 SPLIT_SEARCH。
pub const SPLIT_SEARCH: u32 = 40;

/// 帯の末尾の天候の候補。先に書いたものを先に当てる(Python 版 KNOWN_WEATHER と同じ順)。
pub const KNOWN_WEATHER: [&str; 15] = [
    "Partly Cloudy", "Light Rain", "Heavy Rain", "Light Snow", "Heavy Snow",
    "Overcast", "Clear", "Sunny", "Cloudy", "Rain", "Snow", "Fog", "Foggy", "Mist", "Night",
];

/// 結果画面の 1 行(順位・名前・車名と、列の値)。values は time / penalty / diff / split1… のキー。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResultRow {
    #[serde(flatten)]
    pub values: BTreeMap<String, String>,
    pub driver: String,
    pub car: String,
    pub pos: String,
    pub mark: String,
    pub highlight: bool,
}

/// 結果画面の解析結果。Python 版 parse_results の dict と同じキー。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Results {
    pub kind: Kind,
    pub mode: String,
    pub stage: String,
    pub weather: String,
    pub rows: Vec<ResultRow>,
    pub theoretical: BTreeMap<String, String>,
}

static MARK_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(PB|SB|WR)\b").unwrap());
static POS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{1,3}$").unwrap());
static STAGE_TAIL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s*[|｜]?\s*STAGE\s*\d+\s*OF\s*\d+.*$").unwrap());
static DOT_SEP_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*[·•]\s*").unwrap());
static SPACES_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

/// 帯の箱を左から並べた文字の列。OCR の箱が横に重なり、前の箱の末尾の文字が次の箱の先頭にも
/// 入ることがある('Stora Jangen' + 'n | Partly ')。重なった箱では、その重複を次の箱から取り除く。
pub fn band_words(band: &[&OcrBox]) -> Vec<String> {
    let mut sorted: Vec<&OcrBox> = band.to_vec();
    sorted.sort_by(|a, b| fcmp(a.x0, b.x0));
    let mut out: Vec<String> = Vec::new();
    let mut prev: Option<&OcrBox> = None;
    for b in sorted {
        let mut text: Vec<char> = b.text.chars().collect();
        if let Some(p) = prev {
            if b.x0 < p.x1 {
                let prev_chars: Vec<char> = p.text.chars().collect();
                let max = prev_chars.len().min(text.len());
                let k = (1..=max).rev().find(|&k| prev_chars.ends_with(&text[..k])).unwrap_or(0);
                text = text[k..].to_vec();
            }
        }
        out.push(text.iter().collect());
        prev = Some(b);
    }
    out
}

/// 帯の文字 'Orewa |Partly Cloudy' を (ステージ, 天候) に分ける。Python 版 split_title。
///
/// クイックプレイ(オンライン)の帯は 'ステージ名 | STAGE 1 OF 2' で、天候が無い。区切りの '|' は読めず、
/// 代わりに '·' などの記号が混ざることがある。天候の OCR の揺れ('Partly C loudy')は snap_weather で直す。
pub fn split_title(words: &[String], known_stage: Option<&str>) -> (String, String) {
    let (stage, weather) = split_title_raw(words, known_stage);
    (stage, snap_weather(&weather))
}

/// 帯の天候として名前を寄せる先。ゲームの天気 9 種(icons.rs)と KNOWN_WEATHER、帯に出る路面の状態。
fn weather_names() -> impl Iterator<Item = &'static str> {
    const GAME: [&str; 9] = [
        "Clear", "Partly Cloudy", "Cloudy", "Overcast", "Light Rain", "Heavy Rain", "Light Snowfall",
        "Heavy Snowfall", "Storm",
    ];
    GAME.into_iter().chain(KNOWN_WEATHER).chain(["Dry", "Wet"])
}

/// 帯の天候の OCR の揺れを既知の名前に寄せる。空白・記号・大小の違いは norm_key で無視して一致させ
/// ('Partly C loudy')、それでも合わなければ 8 文字以上の名前に限り 1 文字違いまで丸める
/// ('Partly 0 Cloudy')。候補が 1 つに決まらないもの・遠いものは読んだまま返す。
pub fn snap_weather(s: &str) -> String {
    let key = norm_key(s);
    if key.is_empty() {
        return s.to_string();
    }
    if let Some(w) = weather_names().find(|w| norm_key(w) == key) {
        return w.to_string();
    }
    let mut near: Vec<&str> =
        weather_names().filter(|w| norm_key(w).len() >= 8 && edit_distance(&norm_key(w), &key) <= 1).collect();
    near.dedup();
    match near.as_slice() {
        [one] => one.to_string(),
        _ => s.to_string(),
    }
}

/// 2 つの ASCII 文字列の編集距離(挿入・削除・置換を 1 と数える)。
fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

fn split_title_raw(words: &[String], known_stage: Option<&str>) -> (String, String) {
    let joined = words.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let trim_bars = |s: &str| s.trim_matches(|c| c == ' ' || c == '|' || c == '｜').to_string();

    if let Some(m) = STAGE_TAIL_RE.find(&joined) {
        let stage = DOT_SEP_RE.replace_all(&joined[..m.start()], " ");
        let stage = SPACES_RE.replace_all(&stage, " ");
        return (trim_bars(&stage), String::new());
    }
    if joined.contains(['|', '｜']) {
        let (a, b) = joined.split_once(['|', '｜']).unwrap_or((joined.as_str(), ""));
        return (a.trim().to_string(), b.trim().to_string());
    }
    if let Some(ks) = known_stage.filter(|s| !s.is_empty()) {
        if joined.to_lowercase().starts_with(&ks.to_lowercase()) {
            let rest: String = joined.chars().skip(ks.chars().count()).collect();
            return (ks.to_string(), rest.trim().to_string());
        }
    }
    let lower = joined.to_lowercase();
    for w in KNOWN_WEATHER {
        if lower.ends_with(&w.to_lowercase()) {
            let keep = joined.chars().count().saturating_sub(w.chars().count());
            let stage: String = joined.chars().take(keep).collect();
            return (stage.trim().to_string(), w.to_string());
        }
    }
    if words.len() >= 2 {
        return (words[0].trim().to_string(), words[1..].join(" ").trim().to_string());
    }
    (joined, String::new())
}

/// 行の左端の色で、今回の走行(オレンジ)か、Club の白く光る自分の行かを判定する。Python 版 is_highlighted。
pub fn is_highlighted(shot: &Shot, y: f64) -> bool {
    if shot.left_strip.is_empty() {
        return false;
    }
    let n = shot.left_strip.len() as i64;
    let i = ((y * n as f64).trunc() as i64).clamp(0, n - 1) as usize;
    let [r, g, b] = shot.left_strip[i];
    let orange = r > 180 && 30 < g && g < 150 && b < 90; // オレンジ (252, 76, 2) 付近
    let white = r.min(g).min(b) > 200; // Club の LEADERBOARD の STANDINGS では自分の行が白く光る
    orange || white
}

/// 結果画面(STANDINGS / SPLITS)を解析する。Python 版 parse_results(known_stage は帯のステージ名の補助)。
pub fn parse_results(shot: &Shot, known_stage: Option<&str>) -> Results {
    let bs = &shot.boxes;
    let kind = classify(shot);
    let (mode, _) = header(shot);
    let mut band: Vec<&OcrBox> = bs.iter().filter(|b| in_region(b, 0.2, 0.98, 0.2, 0.29)).collect();
    band.sort_by(|a, b| fcmp(a.x0, b.x0));
    let (stage, weather) = split_title(&band_words(&band), known_stage);

    let (hy0, hy1) = (0.27, 0.35);
    let tb = find_label(bs, r"THEORETICAL\s*BEST", 0.0, 0.5, 0.5, 0.95);
    let rows_y1 = tb.map_or(0.95, |t| t.cy() - 0.01);

    // 列見出しの x 座標(名前の順に並ぶ。同じ距離のときは先の見出し)
    let mut cols: Vec<(String, &OcrBox)> = Vec::new();
    if kind == Kind::Standings {
        for (k, p) in [("penalty", "PENALTY"), ("time", "TIME"), ("diff", r"DIFF\.?")] {
            if let Some(c) = find_label(bs, p, 0.0, 1.0, hy0, hy1) {
                cols.push((k.to_string(), c));
            }
        }
    } else {
        for n in 1..=SPLIT_SEARCH {
            if let Some(c) = find_label(bs, &format!(r"SPLIT\s*{n}"), 0.0, 1.0, hy0, hy1) {
                cols.push((format!("split{n}"), c));
            }
        }
    }
    // 列の見出しに最も近い列(0.07 以内)。同じ距離なら先の列
    let nearest_col = |cx: f64| -> Option<&str> {
        let (k, c) = cols.iter().min_by(|a, b| (a.1.cx() - cx).abs().total_cmp(&(b.1.cx() - cx).abs()))?;
        ((c.cx() - cx).abs() < 0.07).then_some(k.as_str())
    };

    let crew = find_label(bs, r"CREW", 0.0, 0.3, hy0, hy1);
    let pos_h = find_label(bs, r"POS\.?", 0.0, 0.2, hy0, hy1);
    // 名前と車名は CREW 見出しの少し右から左揃えで並ぶ。右隣の見出し(CLASS や SPLIT 1)より左側だけを見る。
    // 名前の左には PlayStation のアイコンや国旗がある(OCR が '&' や '米' などと読む)。記号だけの箱は後で捨てる。
    let crew_x0 = crew.map_or(0.09, |c| c.x0 - 0.01);
    let mut crew_x1 = crew_x0 + 0.13;
    if let Some(c) = crew {
        let right_heads: Vec<f64> = bs.iter().filter(|b| in_region(b, c.x1, 1.0, hy0, hy1)).map(|b| b.x0).collect();
        if let Some(min_x) = right_heads.iter().copied().reduce(f64::min) {
            crew_x1 = crew_x1.min(min_x - 0.03);
        }
    }

    // 1 行分の列の値。2 つの値が 1 つの箱にくっついたら、文字位置で按分する
    let parse_row_values = |row: &[&OcrBox]| -> BTreeMap<String, String> {
        let mut vals: BTreeMap<String, String> = BTreeMap::new();
        for b in row {
            let ts = find_times(&b.text);
            if ts.is_empty() && is_dnf(&b.text) && nearest_col(b.cx()) == Some("time") {
                // Time Trial のリタイアはタイムが 'DNF'
                vals.insert("time".to_string(), "DNF".to_string());
                continue;
            }
            if ts.is_empty() {
                continue;
            }
            if ts.len() == 1 {
                if let Some(k) = nearest_col(b.cx()) {
                    vals.insert(k.to_string(), ts[0].clone());
                }
            } else {
                for (i, t) in ts.iter().enumerate() {
                    let frac = (i as f64 + 0.5) / ts.len() as f64;
                    let x = b.x0 + (b.x1 - b.x0) * frac;
                    if let Some(k) = nearest_col(x) {
                        vals.insert(k.to_string(), t.clone());
                    }
                }
            }
        }
        vals
    };

    // 行は「数値の入った行」を基準に集める(1行 = 名前とその下の車名の2段)
    let mut anchors: Vec<&OcrBox> = bs
        .iter()
        .filter(|b| {
            in_region(b, 0.3, 1.0, hy1, rows_y1)
                && (!find_times(&b.text).is_empty() || (kind == Kind::Standings && is_dnf(&b.text)))
        })
        .collect();
    anchors.sort_by(|a, b| fcmp(a.cy(), b.cy()));
    let mut row_ys: Vec<f64> = Vec::new();
    for b in anchors {
        if row_ys.last().is_none_or(|&last| b.cy() - last > 0.025) {
            row_ys.push(b.cy());
        }
    }

    let mut rows = Vec::new();
    for y in row_ys {
        let rb: Vec<&OcrBox> = bs
            .iter()
            .filter(|b| (b.cy() - y).abs() < 0.022 && in_region(b, 0.0, 1.0, hy1, rows_y1))
            .collect();
        let mut crew_boxes: Vec<&OcrBox> = bs
            .iter()
            .filter(|b| {
                crew_x0 <= b.x0
                    && b.x0 <= crew_x1
                    && -0.022 < b.cy() - y
                    && b.cy() - y < 0.035
                    && in_region(b, 0.0, 1.0, hy1, rows_y1)
            })
            .collect();
        crew_boxes.sort_by(|a, b| fcmp(a.cy(), b.cy()));
        let values = parse_row_values(&rb);
        // 記号だけの箱は捨てる
        let crew_boxes: Vec<&OcrBox> = crew_boxes
            .into_iter()
            .filter(|b| b.text.chars().filter(|c| c.is_ascii_alphanumeric()).count() >= 3)
            .collect();
        let driver = crew_boxes.first().map_or(String::new(), |b| b.text.trim().to_string());
        let car = crew_boxes.get(1).map_or(String::new(), |b| b.text.trim().to_string());
        let px = pos_h.map_or(0.065, |p| p.cx());
        let pos = rb
            .iter()
            .find(|b| (b.cx() - px).abs() < 0.03 && POS_RE.is_match(b.text.trim()))
            .map_or(String::new(), |b| b.text.trim().to_string());
        let mut marks: Vec<String> = Vec::new();
        for b in &rb {
            for c in MARK_RE.captures_iter(&b.text) {
                let m = c[1].to_string();
                if !marks.contains(&m) {
                    marks.push(m);
                }
            }
        }
        rows.push(ResultRow {
            values,
            driver,
            car,
            pos,
            mark: marks.join(" "),
            highlight: is_highlighted(shot, y),
        });
    }

    let theoretical = match tb {
        Some(t) => {
            let tb_boxes: Vec<&OcrBox> = bs.iter().filter(|b| 0.0 < b.cy() - t.cy() && b.cy() - t.cy() < 0.09).collect();
            parse_row_values(&tb_boxes)
        }
        None => BTreeMap::new(),
    };

    Results { kind, mode, stage, weather, rows, theoretical }
}
