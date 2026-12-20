//! 画面のアイコン(天気・路面のコンディション)を見分ける。
//!
//! アイコンは文字ではないので OCR では読めない。取り込みでは、アイコンの範囲を ICON_SIZE × ICON_SIZE に
//! 縮めた画素をキャッシュに覚え(CacheData の weather_icon / condition_icon / cards)、判定は取り込みのたびに
//! 見本と比べて行う(見本を直せば、画像を読み直さずに全部に反映される)。比べるのは丸の内側だけ
//! (四隅には背景が写り、画面ごとに違う)。どの見本とも離れていれば None(その項目は空のまま)。
//!
//! 読む場所:
//! - サービスエリア画面: 地図の右上の天気(青い丸)と、路面の円グラフの中のコンディション。位置は決まっている
//!   (4K の実物 16 枚で同じ)。
//! - Clubs / QUICK PLAY の STAGES 画面: ステージのカードが横に並び、送るとずれる。天気の青い丸を画素で探し、
//!   コンディションはそこからの決まった位置(find_cards)。選ばれたカードは天気の丸だけ大きい(125 → 141 画素、4K)。
//!
//! 天気はゲームの 9 種類(Clear, Partly Cloudy, Cloudy, Overcast, Light Rain, Heavy Rain, Light Snowfall,
//! Heavy Snowfall, Storm。作者がゲームの画面で確かめた名前)。アイコンとの対応は絵から決めた
//! (雲 1 つ = Cloudy、雲 2 つ = Overcast、雨粒 = Light Rain、雨の筋 = Heavy Rain、雪 2 つ = Light Snowfall、
//! 雪たくさん = Heavy Snowfall、雷 = Storm)。
//! 路面のコンディションはゲームの 3 種類(Dry, Wet, Snow)。絵は 金色の湯気 = Dry、水の絵 3 段階
//! (しずく 1 つ・しずく 3 つ・水の上の車)= Wet。Snow の絵はまだ見ていない(雪のコースも Dry の絵だった)。

use std::path::Path;
use std::sync::LazyLock;

use anyhow::Result;
use image::{imageops, RgbImage};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::shot::OcrBox;

/// 路面の文字('82% Heavy Gravel')。
static SURFACE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{1,3}\s*%").unwrap());

/// キャッシュに覚える画素の一辺。
pub const ICON_SIZE: u32 = 12;
/// サービスエリア画面の天気アイコン(青い丸)の外接矩形。16:9 の画面に対する割合 (x0, y0, x1, y1)。
pub const ICON_REGION: (f64, f64, f64, f64) = (0.2284, 0.2894, 0.2609, 0.3472);
/// サービスエリア画面の路面のコンディション(円グラフの中の丸、4K で 116 画素)。(x0, y0, x1, y1)。
pub const CONDITION_REGION: (f64, f64, f64, f64) =
    (398.0 / 3840.0, 1388.0 / 2160.0, 514.0 / 3840.0, 1504.0 / 2160.0);
/// 天気: 見本との差(丸の内側の画素ごと・色ごとの差の絶対値の平均)がこれより大きければ、知らないアイコンとして None。
/// 同じアイコンは 4K で差 0、1080p に縮めた画像や JPEG でも 2.7 以下(2026-12-19 に実物で測った)。
/// 一番似ている別の天気どうし(Light Rain と Light Snowfall)は 1080p や JPEG にしても 5.9 以上離れている。
const WEATHER_MAX_DISTANCE: f64 = 4.0;
/// PC の画面を撮った画像(OBS のプレビューの窓、1366×768)では、同じ Cloudy の絵でも差が 6.9 だった(次に近い Overcast は 25.6)。
/// この差までは、別の天気の見本が WEATHER_LOOSE_MARGIN 倍以上離れているときだけ決める。
const WEATHER_LOOSE_DISTANCE: f64 = 10.0;
const WEATHER_LOOSE_MARGIN: f64 = 2.0;
/// 路面のコンディション: 同じ絵でも、カードの種類(路面の行数・Clubs)で位置が 1〜2 画素ずれて差が 9 まで出る。
/// Dry と Wet の見本は 71 以上、Wet の 3 段階どうしも 23 以上離れているので、広めにしてよい。
const CONDITION_MAX_DISTANCE: f64 = 15.0;
/// 比べる丸の半径(ICON_SIZE の画素で。中心は (ICON_SIZE - 1) / 2)。丸の縁と四隅は使わない。
const MASK_RADIUS: f64 = 5.0;

/// STAGES 画面のカード 1 枚分のアイコン。x, y は天気の丸の中心(画面に対する割合)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardIcons {
    pub x: f64,
    pub y: f64,
    pub weather: Vec<[u8; 3]>,
    pub condition: Vec<[u8; 3]>,
}

/// 範囲 (x0, y0, x1, y1)(割合)を切り出し、ICON_SIZE × ICON_SIZE に縮めた画素(行ごと、左から)。
pub fn region_pixels(frame: &RgbImage, region: (f64, f64, f64, f64)) -> Vec<[u8; 3]> {
    let (w, h) = (frame.width() as f64, frame.height() as f64);
    let (x0, y0, x1, y1) = region;
    let px = |x: f64, y: f64| ((x * w).round() as u32, (y * h).round() as u32);
    let (cx, cy) = px(x0, y0);
    let (ex, ey) = px(x1, y1);
    crop_pixels(frame, cx, cy, ex.saturating_sub(cx), ey.saturating_sub(cy))
}

fn crop_pixels(frame: &RgbImage, x: u32, y: u32, w: u32, h: u32) -> Vec<[u8; 3]> {
    let x = x.min(frame.width().saturating_sub(1));
    let y = y.min(frame.height().saturating_sub(1));
    let w = w.clamp(1, frame.width() - x);
    let h = h.clamp(1, frame.height() - y);
    let crop = imageops::crop_imm(frame, x, y, w, h).to_image();
    let small = imageops::resize(&crop, ICON_SIZE, ICON_SIZE, imageops::FilterType::Triangle);
    small.pixels().map(|p| p.0).collect()
}

/// サービスエリア画面の天気アイコンの画素。
pub fn icon_pixels(frame: &RgbImage) -> Vec<[u8; 3]> {
    region_pixels(frame, ICON_REGION)
}

/// サービスエリア画面の路面のコンディションの画素。
pub fn condition_pixels(frame: &RgbImage) -> Vec<[u8; 3]> {
    region_pixels(frame, CONDITION_REGION)
}

/// 天気の丸の青(背景の青。白や黄色の絵の部分は入らない)。
fn is_icon_blue(p: &image::Rgb<u8>) -> bool {
    let [r, g, b] = p.0;
    b > 150 && r < 90 && (101..190).contains(&g)
}

/// STAGES 画面のカードを、天気の青い丸から探す(左から順)。画面の端で切れた丸は使わない。
/// boxes は同じ画面の OCR の結果(路面のコンディションの位置を、路面の文字から決める)。
pub fn find_cards(frame: &RgbImage, boxes: &[OcrBox]) -> Vec<CardIcons> {
    let (w, h) = (frame.width(), frame.height());
    // 4K を 1 とした大きさ
    let k = w as f64 / 3840.0;
    let (y0, y1) = ((h as f64 * 0.26) as u32, (h as f64 * 0.36) as u32);
    let cols: Vec<u32> = (0..w).filter(|&x| (y0..y1).any(|y| is_icon_blue(frame.get_pixel(x, y)))).collect();
    let mut groups: Vec<(u32, u32)> = Vec::new();
    for x in cols {
        match groups.last_mut() {
            Some((_, end)) if x <= *end + (8.0 * k).ceil() as u32 => *end = x,
            _ => groups.push((x, x)),
        }
    }
    let mut out = Vec::new();
    for (gx0, gx1) in groups {
        let size_w = (gx1 - gx0 + 1) as f64 / k;
        if !(118.0..=150.0).contains(&size_w) || gx0 == 0 || gx1 + 1 >= w {
            continue;
        }
        // 丸の下端は確か。選ばれたカードは丸の上にも青い強調があるので、上端は「下端 − 幅」で決める
        let Some(gy1) = (y0..y1).rev().find(|&y| (gx0..=gx1).any(|x| is_icon_blue(frame.get_pixel(x, y)))) else {
            continue;
        };
        let Some(gy0) = (gy1 + 1).checked_sub(gx1 - gx0 + 1) else { continue };
        let (cx, cy) = ((gx0 + gx1) as f64 / 2.0, (gy0 + gy1) as f64 / 2.0);
        // コンディションの丸(4K で 116 画素)は、路面の文字('82% Heavy Gravel' など)の左端から 92 画素左が中心
        // (絵と文字はまとめてカードの中央に寄せられるので、天気の丸からの距離は文字の長さで変わる)。
        // 縦は天気の丸の中心から +748。選ばれたカードは天気の丸が大きく(141)、そのぶん +756(実物で測った)。
        // 文字が読めなければ、天気の丸の中心から -539(路面が 3 行のカードの多く)。
        let grow = size_w - 125.0;
        let fx = cx / w as f64;
        let text_x0 = boxes
            .iter()
            .filter(|b| SURFACE_RE.is_match(b.text.trim()) && b.cy() > 0.6 && b.cy() < 0.72)
            .filter(|b| b.cx() > fx - 0.205 && b.cx() < fx + 0.03)
            .map(|b| b.x0)
            .min_by(f64::total_cmp);
        let ccx = match text_x0 {
            Some(x0) => x0 * w as f64 - 92.0 * k,
            None => cx + (-539.0 - grow * 0.5) * k,
        };
        let half = 58.0 * k;
        let (ccx, ccy) = (ccx - half, cy + (748.0 + grow * 0.5) * k - half);
        let condition = if ccx >= 0.0 && ccy >= 0.0 {
            crop_pixels(frame, ccx.round() as u32, ccy.round() as u32, (116.0 * k).round() as u32, (116.0 * k).round() as u32)
        } else {
            vec![]
        };
        out.push(CardIcons {
            x: cx / w as f64,
            y: cy / h as f64,
            weather: crop_pixels(frame, gx0, gy0, gx1 - gx0 + 1, gy1 - gy0 + 1),
            condition,
        });
    }
    out
}

/// 画像ファイルを 16:9 の画面にして渡す(キャッシュに無い古い画面のため)。
/// 16:9 でない画像(PC 版の枠付きなど)は位置が決まらないので None。
pub fn with_frame<T>(path: &Path, frame: Option<[u32; 4]>, f: impl FnOnce(&RgbImage) -> T) -> Result<Option<T>> {
    let img = image::open(path)?.to_rgb8();
    // 読んだ枠(キャッシュの frame)、無ければ黒帯に挟まれた画面、どちらも無ければ 16:9 の画像そのもの
    if let Some([x, y, w, h]) = frame.or_else(|| crate::ocr::find_game_rect(&img)) {
        if x + w <= img.width() && y + h <= img.height() {
            return Ok(Some(f(&image::imageops::crop_imm(&img, x, y, w, h).to_image())));
        }
    }
    if !crate::ocr::is_16_9(img.width(), img.height()) {
        return Ok(None);
    }
    Ok(Some(f(&crate::ocr::crop_16_9(&img))))
}

/// 名前と画素。
type Template = (&'static str, Vec<[u8; 3]>);

fn decode(list: &[(&'static str, &str)]) -> Vec<Template> {
    list.iter().map(|(name, hex)| (*name, from_hex(hex).expect("アイコンの見本"))).collect()
}

/// 天気の見本(名前と、ICON_SIZE × ICON_SIZE の RGB を 16 進で並べたもの)。`titanokorys-cli icons <画像>…` の出力から作る。
static WEATHER: LazyLock<Vec<Template>> = LazyLock::new(|| decode(&include!("weather_templates.in")));
/// 路面のコンディションの見本(同じ名前が何枚あってもよい)。
static CONDITION: LazyLock<Vec<Template>> = LazyLock::new(|| decode(&include!("condition_templates.in")));

/// 画素を 16 進の文字列にする(見本を作るため)。
pub fn to_hex(px: &[[u8; 3]]) -> String {
    px.iter().flat_map(|p| p.iter()).map(|v| format!("{v:02x}")).collect()
}

fn from_hex(s: &str) -> Option<Vec<[u8; 3]>> {
    let bytes: Option<Vec<u8>> =
        (0..s.len()).step_by(2).map(|i| s.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect();
    let bytes = bytes?;
    (bytes.len() % 3 == 0).then(|| bytes.chunks(3).map(|c| [c[0], c[1], c[2]]).collect())
}

/// 丸の内側の画素か(i は行ごと・左からの番号)。
fn in_mask(i: usize) -> bool {
    let n = ICON_SIZE as usize;
    let c = (ICON_SIZE as f64 - 1.0) / 2.0;
    let (x, y) = ((i % n) as f64, (i / n) as f64);
    (x - c).powi(2) + (y - c).powi(2) <= MASK_RADIUS * MASK_RADIUS
}

/// 2 つのアイコンの差(丸の内側の画素ごと・色ごとの差の絶対値の平均)。
fn distance(a: &[[u8; 3]], b: &[[u8; 3]]) -> f64 {
    let (mut sum, mut n) = (0u64, 0u64);
    for (_, (p, q)) in a.iter().zip(b).enumerate().filter(|(i, _)| in_mask(*i)) {
        sum += p.iter().zip(q).map(|(x, y)| (*x as i64 - *y as i64).unsigned_abs()).sum::<u64>();
        n += 3;
    }
    sum as f64 / n.max(1) as f64
}

fn classify(set: &[Template], px: &[[u8; 3]], max: f64) -> Option<&'static str> {
    nearest(set, px).filter(|(_, d, _)| *d <= max).map(|(name, ..)| name)
}

/// いちばん近い見本の名前と差、別の名前でいちばん近い見本の差(無ければ無限大)。
fn nearest(set: &[Template], px: &[[u8; 3]]) -> Option<(&'static str, f64, f64)> {
    if px.len() != (ICON_SIZE * ICON_SIZE) as usize {
        return None;
    }
    let mut ds: Vec<(&'static str, f64)> = set.iter().map(|(name, t)| (*name, distance(px, t))).collect();
    ds.sort_by(|a, b| a.1.total_cmp(&b.1));
    let (name, d) = *ds.first()?;
    let other = ds.iter().find(|(n, _)| *n != name).map_or(f64::INFINITY, |(_, d)| *d);
    Some((name, d, other))
}

/// 天気アイコンの画素から天気の名前を決める。差が WEATHER_MAX_DISTANCE までなら決める。PC の画面を撮った画像は
/// 解像度が低く色も少し違うので差が大きくなる。WEATHER_LOOSE_DISTANCE までは、別の天気の見本が
/// WEATHER_LOOSE_MARGIN 倍以上離れているときだけ決める(見本どうしは近いもので差 5.9。取り違えないため)。
pub fn weather(px: &[[u8; 3]]) -> Option<&'static str> {
    let (name, d, other) = nearest(&WEATHER, px)?;
    (d <= WEATHER_MAX_DISTANCE || (d <= WEATHER_LOOSE_DISTANCE && other >= d * WEATHER_LOOSE_MARGIN)).then_some(name)
}

/// 路面のコンディションの画素から名前(Dry / Wet / Snow)を決める。
pub fn condition(px: &[[u8; 3]]) -> Option<&'static str> {
    classify(&CONDITION, px, CONDITION_MAX_DISTANCE)
}

/// その天気の見本の画素(テストで、アイコンのある画面を作るため)。
pub fn weather_template(name: &str) -> Option<Vec<[u8; 3]>> {
    WEATHER.iter().find(|(n, _)| *n == name).map(|(_, t)| t.clone())
}

/// そのコンディションの見本の画素(同じ名前が何枚かあれば最初のもの)。
pub fn condition_template(name: &str) -> Option<Vec<[u8; 3]>> {
    CONDITION.iter().find(|(n, _)| *n == name).map(|(_, t)| t.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_decode_to_icon_size() {
        for (name, t) in WEATHER.iter().chain(CONDITION.iter()) {
            assert_eq!(t.len(), (ICON_SIZE * ICON_SIZE) as usize, "{name}");
        }
    }

    #[test]
    fn weather_templates_are_the_nine_game_weathers() {
        // 選ばれたカード用の見本は同じ名前で後ろに足してある。名前の種類が 9 つであること
        let mut names: Vec<&str> = Vec::new();
        for (n, _) in WEATHER.iter() {
            if !names.contains(n) {
                names.push(n);
            }
        }
        assert_eq!(
            names,
            ["Clear", "Partly Cloudy", "Cloudy", "Overcast", "Light Rain", "Heavy Rain", "Light Snowfall",
             "Heavy Snowfall", "Storm"]
        );
        for (name, t) in WEATHER.iter() {
            assert_eq!(weather(t), Some(*name));
        }
    }

    #[test]
    fn condition_templates_use_the_game_names() {
        for (name, t) in CONDITION.iter() {
            assert!(["Dry", "Wet", "Snow"].contains(name), "{name}");
            assert_eq!(condition(t), Some(*name));
        }
    }

    #[test]
    fn unknown_or_missing_icons_are_none() {
        assert_eq!(weather(&[]), None, "キャッシュに画素が無い(16:9 でない画像)");
        let black = vec![[0u8; 3]; (ICON_SIZE * ICON_SIZE) as usize];
        assert_eq!(weather(&black), None, "どの見本とも離れている");
        assert_eq!(condition(&black), None);
    }

    /// PC の画面を撮った画像(OBS のプレビューの窓、1366×768。サービスエリアの Hokono Lake)の天気と路面のアイコン。
    const PC_CLOUDY: &str = "37354a37364c31445e286b8d1a84ad138cb7128db71684ad1e6a8e28425c2e2f46302e442c2c4326405d1a749c118fbc0e94c20d96c30d97c20e96c11093be187ea6264b672e2e452639541a739b1091c00e94c30e95c30e96c30f97c20d97c20d97c20e96c1187fa627425e205d80138dbb0d93c30e94c22a9ec673c0d988c9de51b2cf1699c20e98c21095be1e6e921b7ca51292c1269dc74caeceb3dde8e9f9fceafafddff4f765bad20f98c20f99c3188ab21986b239a0c5bee2eceaf9fbf1fdfef0fefff0fefff1fefebde1e932a4c61498c2148db71c80a972b2c8f5fdfdf7fffff7fffff7fffff7fffff8fffff3fbfcd7eef362abc31882ac1e779e56a1bce7f4f6fbfffffcfffffcfffffcfffffcfffffcfffff9fefe85bacb1d7ea6225f7f1d83ab5da8c393c3d597c4d697c4d697c4d697c4d697c4d688bed23791b3216a8e2b3e571d70951582ac1682ae1682af1682af1682af1682af1682af1682ae1d769d2a425e2f2f4428425d1d70961580ac1481ae1481ae1481ae1481ae1581ad1b769d284965312d44302e442f2e452b3c55206083187aa21681ac1681ac197ca61f67892a415b312e43332b42";
    const PC_WET: &str = "4e55534d4f51484357525f8f5a7bc05a82ce5a82ce5a7cc25563954c45594d4d504f55544d50514c4b625971ad5d83cb6288cb4d77c66388ca527cc76085ca6a7fb24e4a634e4e504b4656596fa95a80c9a8bdde92abd37897cbc1d1e6688ac6b4c6e08ba6d25a72af4c4658515983577ec9698bc6e1eaf28ca5d0bccde4c8d7ea87a2cfe4edf47a98ce567eca565e8b5d76b16a94d76b92d185a3d7698cca8aa7d68aa6d66a8dca85a4d86a90d16d96d95f79b76686c68bb5ec7099d493b7e483a5d893b2dd96b4df82a4d896bbe5729ad58eb8ee6d8ecf6183c67ba5e08ab3ea7da5de88ade28aafe18aaee189aee27ea6df88b1e87fa9e3678ace5d77b5547ecc6892d77da8e484aee983ade783ade784aee97fa9e66994d7557ecb5d79b9555d8a5e84cf5b84d25983d15d86d35f88d45f89d45d86d35982d15a84d25e85d15861904e4a5e5e75b25c85d2446bbf4168bd4168bd4168bd4168bd4269bd5981d05f78b74f485d4f505352506b5e77b65980ce5780d05881d05781d05780d05980cf5e78b953506c4f4e524f5554504f53514c655a6aa06183c9608ad5608ad56284cb5d6ca4534c664f4e524e5554";

    #[test]
    fn icons_of_a_pc_screen_capture_are_named_when_the_other_weathers_are_far() {
        let px = from_hex(PC_CLOUDY).unwrap();
        let (_, near, other) = nearest(&WEATHER, &px).unwrap();
        assert!(near > WEATHER_MAX_DISTANCE && near <= WEATHER_LOOSE_DISTANCE, "差 {near}");
        assert!(other >= near * WEATHER_LOOSE_MARGIN, "別の天気 {other}");
        assert_eq!(weather(&px), Some("Cloudy"));
        assert_eq!(condition(&from_hex(PC_WET).unwrap()), Some("Wet"));
        // 白い光などで崩れた絵(どの見本とも遠い)は決めない
        let washed: Vec<[u8; 3]> = px.iter().map(|p| p.map(|v| v / 2 + 120)).collect();
        assert_eq!(weather(&washed), None);
    }

    #[test]
    fn hex_round_trips() {
        let px = vec![[0u8, 127, 255], [1, 2, 3]];
        assert_eq!(from_hex(&to_hex(&px)), Some(px));
    }

    #[test]
    fn icon_pixels_reads_the_region_of_a_16_9_frame() {
        // アイコンの範囲だけ赤い 1920×1080 の画面 → 全画素が赤
        let mut img = RgbImage::from_pixel(1920, 1080, image::Rgb([0, 0, 0]));
        let (x0, y0, x1, y1) = ICON_REGION;
        for y in (y0 * 1080.0) as u32..(y1 * 1080.0).ceil() as u32 + 1 {
            for x in (x0 * 1920.0) as u32..(x1 * 1920.0).ceil() as u32 + 1 {
                img.put_pixel(x, y, image::Rgb([200, 0, 0]));
            }
        }
        let px = icon_pixels(&img);
        assert_eq!(px.len(), (ICON_SIZE * ICON_SIZE) as usize);
        assert!(px.iter().all(|p| *p == [200, 0, 0]), "{px:?}");
    }

    #[test]
    fn find_cards_finds_whole_blue_circles_only() {
        // 1920×1080 に、天気の丸の大きさ(4K で 125 = 62.5 画素)の青い四角を 2 つ。右端で切れたものは使わない
        let mut img = RgbImage::from_pixel(1920, 1080, image::Rgb([10, 10, 10]));
        let blue = image::Rgb([30, 140, 200]);
        for (x0, w) in [(400u32, 62u32), (1880, 40)] {
            for y in 300..362 {
                for x in x0..(x0 + w).min(1920) {
                    img.put_pixel(x, y, blue);
                }
            }
        }
        let cards = find_cards(&img, &[]);
        assert_eq!(cards.len(), 1, "{cards:?}");
        assert!((cards[0].x - 430.5 / 1920.0).abs() < 1e-9);
        assert_eq!(cards[0].weather.len(), (ICON_SIZE * ICON_SIZE) as usize);
        assert_eq!(cards[0].condition.len(), (ICON_SIZE * ICON_SIZE) as usize);
    }
}
