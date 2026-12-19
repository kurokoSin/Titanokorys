//! Clubs / QUICK PLAY の STAGES 画面(イベントのステージのカードが横に並ぶ)の読み取り。
//!
//! カードごとに、番号とコース名(上の帯)、Time of Day(下の段の文字)、天気と路面のコンディション(アイコン。
//! 画素は取り込みのときに icons::find_cards で読んで Shot::cards にある)。カードは送るとずれるので、
//! 位置は天気の丸の中心から決める。画面の端で切れたカード(天気の丸が欠けている)は読まない。

use std::sync::LazyLock;

use regex::Regex;

use super::{fcmp, py_round2};
use crate::icons;
use crate::shot::{OcrBox, Shot};

/// ゲームの Time of Day(作者がゲームの画面で確かめた 7 種類)。カードの 'Unknown' は記録しない。
pub const TIMES_OF_DAY: [&str; 7] = ["Dawn", "Sunrise", "Morning", "Afternoon", "Sunset", "Dusk", "Night"];

/// カード 1 枚。読めなかった項目は None。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StageCard {
    /// 左上の番号(01 → 1)。
    pub no: Option<u32>,
    pub stage: String,
    pub time_of_day: Option<String>,
    pub weather: Option<String>,
    pub condition: Option<String>,
}

static NO_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(\d{1,2})\s*(.*)$").unwrap());

/// カードの左右の端(天気の丸の中心 x からの割合)。選ばれたカードは少し大きいので広めに取る。
const CARD_LEFT: f64 = 0.205;
const CARD_RIGHT: f64 = 0.03;

fn in_card(b: &OcrBox, cx: f64) -> bool {
    b.cx() > cx - CARD_LEFT && b.cx() < cx + CARD_RIGHT
}

/// STAGES 画面のカードを左から読む。
pub fn parse_stages(shot: &Shot) -> Vec<StageCard> {
    shot.cards.iter().map(|card| read_card(shot, card)).collect()
}

fn read_card(shot: &Shot, card: &icons::CardIcons) -> StageCard {
    let boxes: Vec<&OcrBox> = shot.boxes.iter().filter(|b| in_card(b, card.x)).collect();
    // 上の帯: 番号とコース名。長い名前は 2 行に折り返される('La Bollène-Vésubie - Peïra' / 'Cava')。
    // 選ばれたカードの 'IN PROGRESS' の札(帯の少し下)は入れない
    let mut title: Vec<&OcrBox> = boxes.iter().copied().filter(|b| b.cy() > 0.17 && b.cy() < 0.255).collect();
    title.sort_by(|a, b| fcmp(py_round2(a.cy()), py_round2(b.cy())).then(fcmp(a.x0, b.x0)));
    let joined = title.iter().map(|b| b.text.trim()).collect::<Vec<_>>().join(" ");
    let (no, stage) = match NO_RE.captures(&joined) {
        Some(c) => (c[1].parse().ok(), c[2].trim().to_string()),
        None => (None, joined.trim().to_string()),
    };
    StageCard {
        no,
        stage,
        time_of_day: time_of_day(&boxes),
        weather: icons::weather(&card.weather).map(str::to_string),
        condition: icons::condition(&card.condition).map(str::to_string),
    }
}

/// 'Time of Day' の見出しの真下の文字。7 種類のどれかのときだけ。
fn time_of_day(boxes: &[&OcrBox]) -> Option<String> {
    let label = boxes.iter().find(|b| b.text.trim().eq_ignore_ascii_case("time of day") && b.cy() > 0.6)?;
    boxes
        .iter()
        .filter(|b| b.cy() - label.cy() > 0.01 && b.cy() - label.cy() < 0.06 && (b.x0 - label.x0).abs() < 0.03)
        .find_map(|b| TIMES_OF_DAY.iter().find(|t| t.eq_ignore_ascii_case(b.text.trim())))
        .map(|t| t.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn bx(text: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> OcrBox {
        OcrBox { text: text.into(), x0, y0, x1, y1, score: 0.9 }
    }

    fn shot(boxes: Vec<OcrBox>, cards: Vec<icons::CardIcons>) -> Shot {
        Shot {
            name: "x.png".into(),
            taken_at: NaiveDate::from_ymd_opt(2026, 12, 19).unwrap().and_hms_opt(11, 25, 52).unwrap(),
            boxes,
            left_strip: vec![],
            spec_boxes: vec![],
            name_boxes: vec![],
            source: Default::default(),
            weather_icon: vec![],
            condition_icon: vec![],
            cards,
        }
    }

    fn card(x: f64, weather: &str, condition: &str) -> icons::CardIcons {
        icons::CardIcons {
            x,
            y: 0.306,
            weather: icons::weather_template(weather).unwrap(),
            condition: icons::condition_template(condition).unwrap(),
        }
    }

    #[test]
    fn reads_number_name_time_of_day_and_icons_per_card() {
        // QUICK PLAY / STAGES の 2 枚目と 3 枚目(1280 幅の画面の位置を割合にしたもの)
        let boxes = vec![
            bx("02", 0.285, 0.19, 0.31, 0.235),
            bx("Nakuru", 0.323, 0.2, 0.37, 0.225),
            bx("Time of Day", 0.292, 0.765, 0.35, 0.785),
            bx("Sunrise", 0.292, 0.785, 0.34, 0.81),
            bx("Service Area", 0.395, 0.765, 0.45, 0.785),
            bx("None", 0.395, 0.785, 0.42, 0.81),
            bx("03 La Bollène-Vésubie - Peïra", 0.513, 0.19, 0.72, 0.21),
            bx("Cava", 0.552, 0.215, 0.58, 0.235),
            bx("Time of Day", 0.52, 0.765, 0.58, 0.785),
            bx("Unknown", 0.52, 0.785, 0.57, 0.81),
        ];
        let s = shot(boxes, vec![card(0.47, "Partly Cloudy", "Dry"), card(0.7, "Storm", "Wet")]);
        let cards = parse_stages(&s);
        assert_eq!(
            cards,
            vec![
                StageCard {
                    no: Some(2),
                    stage: "Nakuru".into(),
                    time_of_day: Some("Sunrise".into()),
                    weather: Some("Partly Cloudy".into()),
                    condition: Some("Dry".into()),
                },
                StageCard {
                    no: Some(3),
                    stage: "La Bollène-Vésubie - Peïra Cava".into(),
                    time_of_day: None,
                    weather: Some("Storm".into()),
                    condition: Some("Wet".into()),
                },
            ]
        );
    }
}
