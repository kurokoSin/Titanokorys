//! スクショ 1 枚分の OCR 結果(Shot)、キャッシュ JSON(Python 版と同じ形)、sha1、撮影時刻。
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;
use std::time::SystemTime;

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::icons::CardIcons;
use crate::notice::Notice;

pub const CACHE_VERSION: u32 = 1;

/// OCR で読んだ 1 か所(Python の `Box`)。座標は 0〜1 に正規化。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrBox {
    pub text: String,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub score: f64,
}

impl OcrBox {
    pub fn cx(&self) -> f64 {
        (self.x0 + self.x1) / 2.0
    }
    pub fn cy(&self) -> f64 {
        (self.y0 + self.y1) / 2.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Source {
    #[default]
    #[serde(rename = "ps5")]
    Ps5,
    #[serde(rename = "pc")]
    Pc,
}

impl Source {
    fn is_ps5(&self) -> bool {
        *self == Source::Ps5
    }
}

fn version_default() -> u32 {
    0
}

/// キャッシュ JSON の中身。`spec_boxes` / `name_boxes` が None = まだ読んでいない。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CacheData {
    #[serde(default = "version_default")]
    pub version: u32,
    pub boxes: Vec<OcrBox>,
    pub left_strip: Vec<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec_boxes: Option<Vec<OcrBox>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_boxes: Option<Vec<OcrBox>>,
    #[serde(default, skip_serializing_if = "Source::is_ps5")]
    pub source: Source,
    /// サービスエリア画面の天気アイコンを縮めた画素(icons::icon_pixels)。None = まだ読んでいない、
    /// 空 = 位置が決まらない画像。0.1.0 のキャッシュには無い(取り込みのときに画像から足す)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather_icon: Option<Vec<[u8; 3]>>,
    /// サービスエリア画面の路面のコンディションの画素(icons::condition_pixels)。None・空は weather_icon と同じ。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition_icon: Option<Vec<[u8; 3]>>,
    /// STAGES 画面のカードのアイコン(icons::find_cards)。None = まだ読んでいない。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cards: Option<Vec<CardIcons>>,
    /// PC で撮った画像の、読んだ枠 [x, y, 幅, 高さ](画像の中のゲームの画面)。PS5 は None。
    /// PC の画像でこれが無いキャッシュは、窓を撮った画像の枠を探す前に作ったものなので読み直す。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<[u32; 4]>,
}

impl CacheData {
    pub fn new(boxes: Vec<OcrBox>, left_strip: Vec<[u8; 3]>, source: Source) -> Self {
        CacheData { version: CACHE_VERSION, boxes, left_strip, spec_boxes: None, name_boxes: None, source, weather_icon: None, condition_icon: None, cards: None, frame: None }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub name: String,
    pub taken_at: NaiveDateTime,
    pub boxes: Vec<OcrBox>,
    /// 画面左端(順位セルのあたり)の色。y を 1080 分割した各行の RGB。
    pub left_strip: Vec<[u8; 3]>,
    pub spec_boxes: Vec<OcrBox>,
    pub name_boxes: Vec<OcrBox>,
    pub source: Source,
    /// サービスエリア画面の天気アイコンの画素(無ければ空)。
    pub weather_icon: Vec<[u8; 3]>,
    /// サービスエリア画面の路面のコンディションの画素(無ければ空)。
    pub condition_icon: Vec<[u8; 3]>,
    /// STAGES 画面のカードのアイコン(無ければ空)。
    pub cards: Vec<CardIcons>,
}

/// キャッシュの中身。`Unsupported` は WRC の大きさでなかった画像の記録(`{"version":1,"unsupported":true,"window":true}`)で、
/// 読み直さずに飛ばすためのもの。
#[derive(Debug, Clone, PartialEq)]
pub enum CacheEntry {
    Data(CacheData),
    Unsupported,
}

impl CacheEntry {
    /// 読んだ結果だけを取り出す。Unsupported は None。
    pub fn into_data(self) -> Option<CacheData> {
        match self {
            CacheEntry::Data(data) => Some(data),
            CacheEntry::Unsupported => None,
        }
    }
}

/// 大きさが WRC でない画像の記録。フィールドの順は決まった形(`{"version":1,"unsupported":true,"window":true}`)のまま。
/// window は、窓を撮った画像の枠も探したうえでの記録という印。無い記録(0.2.0 より前)は読み直す。
#[derive(Serialize)]
struct UnsupportedFile {
    version: u32,
    unsupported: bool,
    window: bool,
}

/// キャッシュを読む。無い・壊れている・version が違うときは None。
pub fn load_cache(path: &Path) -> Option<CacheEntry> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    if value.get("unsupported") == Some(&serde_json::Value::Bool(true)) {
        let version = value.get("version").and_then(|v| v.as_u64());
        let window = value.get("window") == Some(&serde_json::Value::Bool(true));
        return (version == Some(u64::from(CACHE_VERSION)) && window).then_some(CacheEntry::Unsupported);
    }
    let data: CacheData = serde_json::from_value(value).ok()?;
    (data.version == CACHE_VERSION).then_some(CacheEntry::Data(data))
}

pub fn save_cache(path: &Path, data: &CacheData) -> anyhow::Result<()> {
    write_atomic(path, serde_json::to_string(data)?.as_bytes())?;
    Ok(())
}

/// 大きさが WRC でない画像だと覚える(次の取り込みでは OCR を呼ばない)。
pub fn save_unsupported(path: &Path) -> anyhow::Result<()> {
    let text = serde_json::to_string(&UnsupportedFile { version: CACHE_VERSION, unsupported: true, window: true })?;
    write_atomic(path, text.as_bytes())?;
    Ok(())
}

/// `<path>.tmp` に書いてから名前を変える。途中で止まっても、壊れたキャッシュは残らない。
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

pub fn sha1_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha1::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

// ---------------------------------------------------------------- 撮影時刻

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSource {
    FileName,
    Exif,
    Modified,
}

static NAME_TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(20\d{2})[-_ ]?(\d{2})[-_ ]?(\d{2})[-_ T]?(\d{2})[-_ :.]?(\d{2})[-_ :.]?(\d{2})").unwrap()
});

/// ファイル名の中の日付と時刻。日時として正しいものだけ採る。
pub fn taken_at_from_name(name: &str) -> Option<(NaiveDateTime, TimeSource)> {
    for c in NAME_TIME.captures_iter(name) {
        let n = |i: usize| c[i].parse::<u32>().ok();
        let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(s)) = (n(1), n(2), n(3), n(4), n(5), n(6)) else {
            continue;
        };
        if let Some(t) = NaiveDate::from_ymd_opt(y as i32, mo, d).and_then(|dt| dt.and_hms_opt(h, mi, s)) {
            return Some((t, TimeSource::FileName));
        }
    }
    None
}

fn taken_at_from_exif(path: &Path) -> Option<NaiveDateTime> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    if ext != "jpg" && ext != "jpeg" {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let exif = exif::Reader::new().read_from_container(&mut std::io::BufReader::new(file)).ok()?;
    let field = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)?;
    let text = field.display_value().to_string();
    NaiveDateTime::parse_from_str(text.trim(), "%Y-%m-%d %H:%M:%S").ok()
}

/// 撮影時刻: ファイル名 → EXIF(JPEG) → ファイルの更新日時(ローカル時刻)。
pub fn taken_at(path: &Path) -> (NaiveDateTime, TimeSource) {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        if let Some(r) = taken_at_from_name(name) {
            return r;
        }
    }
    if let Some(t) = taken_at_from_exif(path) {
        return (t, TimeSource::Exif);
    }
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).unwrap_or_else(|_| SystemTime::now());
    (DateTime::<Local>::from(modified).naive_local(), TimeSource::Modified)
}

/// 撮影時刻が怪しいときの注意(名前は呼び出し側が with_name で付ける)。
pub fn time_warning(t: &NaiveDateTime, source: TimeSource) -> Option<Notice> {
    if source == TimeSource::Modified {
        return Some(Notice::new("notice-time-file", &[]));
    }
    let oldest = NaiveDate::from_ymd_opt(2023, 11, 1).unwrap().and_hms_opt(0, 0, 0).unwrap();
    let time = t.format("%Y-%m-%d %H:%M:%S").to_string();
    if *t > Local::now().naive_local() {
        return Some(Notice::new("notice-time-future", &[("time", time.as_str())]));
    }
    if *t < oldest {
        return Some(Notice::new("notice-time-early", &[("time", time.as_str())]));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taken_at_from_file_names() {
        let cases = [
            ("EA SPORTS™ WRC_20261209230323.png", "2026-12-09 23:03:23"),
            ("EA SPORTS™ WRC_20261209225647_1.png", "2026-12-09 22:56:47"),
            // Windows の画面のスクリーンショット(PS5 の画面を PC に映して撮ったもの)
            ("スクリーンショット 2026-12-19 212251.png", "2026-12-19 21:22:51"),
            ("Screenshot 2026-12-09 230323.png", "2026-12-09 23:03:23"),
            ("スクリーンショット 2026-12-09 230323.png", "2026-12-09 23:03:23"),
            ("2026-12-09 23-03-23.png", "2026-12-09 23:03:23"),
            ("2026-12-09_23-03-23.png", "2026-12-09 23:03:23"),
        ];
        for (name, want) in cases {
            let (t, src) = taken_at_from_name(name).unwrap();
            assert_eq!(t.format("%Y-%m-%d %H:%M:%S").to_string(), want, "{name}");
            assert_eq!(src, TimeSource::FileName);
        }
        assert!(taken_at_from_name("IMG_0001.png").is_none());
        assert!(taken_at_from_name("20261399999999.png").is_none()); // 月が 13
    }

    #[test]
    fn modified_time_is_used_and_warned() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("photo.png");
        std::fs::write(&p, b"x").unwrap();
        let (_, src) = taken_at(&p);
        assert_eq!(src, TimeSource::Modified);
        assert_eq!(time_warning(&chrono::Local::now().naive_local(), src).unwrap().key, "notice-time-file");
    }

    #[test]
    fn too_old_or_future_is_warned() {
        let old = chrono::NaiveDate::from_ymd_opt(2020, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap();
        assert!(time_warning(&old, TimeSource::FileName).is_some());
        let ok = chrono::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap().and_hms_opt(23, 3, 23).unwrap();
        assert!(time_warning(&ok, TimeSource::FileName).is_none());
    }

    #[test]
    fn cache_round_trip_and_python_cache_reads() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ocr/20261209230323.json");
        let c = load_cache(&p).and_then(CacheEntry::into_data).unwrap();
        assert!(!c.boxes.is_empty());
        assert_eq!(c.left_strip.len(), 1080);
        let dir = tempfile::tempdir().unwrap();
        let q = dir.path().join("x.json");
        save_cache(&q, &c).unwrap();
        assert_eq!(load_cache(&q).and_then(CacheEntry::into_data).unwrap(), c);
        assert!(!dir.path().join("x.json.tmp").exists(), "一時ファイルは残らない");
    }

    #[test]
    fn unsupported_cache_is_written_exactly_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let q = dir.path().join("x.json");
        save_unsupported(&q).unwrap();
        assert_eq!(std::fs::read_to_string(&q).unwrap(), r#"{"version":1,"unsupported":true,"window":true}"#);
        assert_eq!(load_cache(&q), Some(CacheEntry::Unsupported));
        assert_eq!(load_cache(&q).and_then(CacheEntry::into_data), None);
        // 窓の枠を探す前の記録は、読み直すために無いものとする
        std::fs::write(&q, r#"{"version":1,"unsupported":true}"#).unwrap();
        assert_eq!(load_cache(&q), None);
    }

    #[test]
    fn cache_with_another_version_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let q = dir.path().join("x.json");
        std::fs::write(&q, r#"{"version":2,"unsupported":true}"#).unwrap();
        assert_eq!(load_cache(&q), None);
        std::fs::write(&q, "壊れた JSON").unwrap();
        assert_eq!(load_cache(&q), None);
    }

    #[test]
    fn save_replaces_an_existing_cache_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let q = dir.path().join("x.json");
        std::fs::write(&q, "前の内容").unwrap();
        save_unsupported(&q).unwrap();
        assert_eq!(load_cache(&q), Some(CacheEntry::Unsupported));
        assert!(!dir.path().join("x.json.tmp").exists());
    }

    #[test]
    fn optional_boxes_and_source_keep_python_shape() {
        let mut c = CacheData::new(vec![], vec![[1, 2, 3]], Source::Ps5);
        let s = serde_json::to_string(&c).unwrap();
        assert!(!s.contains("spec_boxes") && !s.contains("source"));
        c.spec_boxes = Some(vec![]);
        c.source = Source::Pc;
        let s = serde_json::to_string(&c).unwrap();
        assert!(s.contains("\"spec_boxes\":[]") && s.contains("\"source\":\"pc\""));
        let back: CacheData = serde_json::from_str(&s).unwrap();
        assert_eq!(back, c);
        assert_eq!(back.name_boxes, None);
    }

    #[test]
    fn sha1_matches_known_value() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(sha1_file(&p).unwrap(), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}
