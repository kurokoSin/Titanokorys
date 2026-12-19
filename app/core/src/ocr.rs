//! OCR(rapidocr-core)。スクショ 1 枚を読み、キャッシュ JSON と同じ形の `CacheData` にする(Python 版 run_ocr / ocr_region)。
//! ONNX Runtime は公式のライブラリをパスで読む。ort 同梱の版は AVX を前提にしていて、AVX の無い CPU では起動直後に止まる。
use std::borrow::Cow;
use std::path::Path;

use anyhow::{Error, Result};
use image::{imageops, RgbImage};
use rapidocr_core::config::PipelineConfig;
use rapidocr_core::model::{model_set_by_name, ModelCache};
use rapidocr_core::runtime::OcrRuntime;
use rapidocr_core::RapidOcr;

use crate::notice::Notice;
use crate::screens::{classify_boxes, Kind, NAME_REGION, SPEC_REGION};
use crate::shot::{CacheData, OcrBox, Source, CACHE_VERSION};

/// OCR の基準の大きさ。4K でも 1080p に縮めてから読む(Python 版 OCR_WIDTH / OCR_HEIGHT)。
pub const OCR_WIDTH: u32 = 1920;
pub const OCR_HEIGHT: u32 = 1080;
/// PC 版の見出しを探す範囲(横 0〜40%、縦 0〜12%)。見出しは (0〜35%, 0〜10%) の中にある。
const HEADER_REGION: (f64, f64, f64, f64) = (0.0, 0.0, 0.40, 0.12);
const FULL_REGION: (f64, f64, f64, f64) = (0.0, 0.0, 1.0, 1.0);
const MODEL_SET: &str = "ppocrv6-small";

/// 16:9 の枠が見つからない(PC 版で WRC の見出しも無い)。`anyhow::Error` から `downcast_ref` して使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotWrcAspect {
    pub width: u32,
    pub height: u32,
}

impl std::fmt::Display for NotWrcAspect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WRC の画面として読めない大きさです({}x{})", self.width, self.height)
    }
}

impl std::error::Error for NotWrcAspect {}

/// OCR の入口。取り込み(ingest)は実装を差し替えてテストできるように、この trait の形で使う。
pub trait Reader {
    /// 画像を読んでキャッシュ JSON と同じ中身にする。
    fn read_image(&mut self, path: &Path) -> Result<CacheData>;
    /// 見出し(左上)だけを読んで、WRC の画面かを調べる。WRC の見出しでなければ None。
    /// 画面の種類は見出しの範囲だけで判定するので、結果画面は Standings / Splits を区別せず ResultsOther になる。
    fn quick_header(&mut self, path: &Path) -> Result<Option<Kind>>;
}

/// 16:9 か(±1%)。
pub fn is_16_9(w: u32, h: u32) -> bool {
    if h == 0 {
        return false;
    }
    let ratio = w as f64 / h as f64;
    (ratio / (16.0 / 9.0) - 1.0).abs() <= 0.01
}

/// 幅 w 高さ h に収まる最大の 16:9 の矩形 (x, y, 幅, 高さ)。center = true なら中央、false なら左上に寄せる。
pub fn max_16_9_rect(w: u32, h: u32, center: bool) -> (u32, u32, u32, u32) {
    let (w64, h64) = (w as u64, h as u64);
    // 横長(21:9 など)は高さいっぱい、縦長(4:3 など)は幅いっぱい
    let (cw, ch) = if w64 * 9 > h64 * 16 {
        ((h64 * 16 / 9) as u32, h)
    } else {
        (w, (w64 * 9 / 16) as u32)
    };
    if center {
        ((w - cw) / 2, (h - ch) / 2, cw, ch)
    } else {
        (0, 0, cw, ch)
    }
}

/// 中央の最大の 16:9 を切り出す(PC 版の試験的な対応)。16:9 の画像は同じものを返す。
pub fn crop_16_9(img: &RgbImage) -> RgbImage {
    crop_rect(img, true)
}

fn crop_rect(img: &RgbImage, center: bool) -> RgbImage {
    let (x, y, w, h) = max_16_9_rect(img.width(), img.height(), center);
    imageops::crop_imm(img, x, y, w, h).to_image()
}

/// 解像度から撮影元を決める。PS5 は 1920×1080 / 3840×2160 の 16:9 だけ。
fn source_of(w: u32, h: u32) -> Source {
    if matches!((w, h), (1920, 1080) | (3840, 2160)) {
        Source::Ps5
    } else {
        Source::Pc
    }
}

/// 1920×1080 に縮める(Lanczos3)。もともとその大きさなら借りるだけ。
fn to_ocr_size(img: &RgbImage) -> Cow<'_, RgbImage> {
    if img.dimensions() == (OCR_WIDTH, OCR_HEIGHT) {
        Cow::Borrowed(img)
    } else {
        Cow::Owned(imageops::resize(img, OCR_WIDTH, OCR_HEIGHT, imageops::FilterType::Lanczos3))
    }
}

/// 画面左端(順位セルのあたり)の帯 x = 幅の 5.0〜5.8% の、行ごとの RGB 平均(整数に切り捨て)。
/// Python 版 run_ocr の left_strip と同じ。img は 1920 幅を前提にする(to_ocr_size の結果)。
fn left_strip(img: &RgbImage) -> Vec<[u8; 3]> {
    let c0 = (OCR_WIDTH as f64 * 0.050) as u32;
    let c1 = (OCR_WIDTH as f64 * 0.058) as u32;
    let n = (c1 - c0) as u64;
    (0..img.height())
        .map(|y| {
            let mut sum = [0u64; 3];
            for x in c0..c1 {
                let px = img.get_pixel(x, y);
                for (s, v) in sum.iter_mut().zip(px.0) {
                    *s += v as u64;
                }
            }
            [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8]
        })
        .collect()
}

fn round_to(v: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (v * k).round() / k
}

/// 読む枠(16:9 の画像)と撮影元。
struct Frame {
    image: RgbImage,
    source: Source,
}

pub struct OcrEngine {
    ocr: RapidOcr,
}

impl OcrEngine {
    /// `models_dir` には fetch_ocr_models.sh で取ったモデルを置く。`ort_lib` は公式の ONNX Runtime(API 1.24 以上)。
    pub fn new(models_dir: &Path, ort_lib: &Path) -> Result<Self> {
        let runtime = OcrRuntime::load_from(ort_lib).map_err(|e| {
            Notice::new("notice-ort-load", &[("path", &ort_lib.display().to_string()), ("error", &format!("{e:#}"))])
        })?;
        let set = model_set_by_name(MODEL_SET).ok_or_else(|| Notice::new("notice-ocr-model-def", &[]))?;
        let cache = ModelCache::new(models_dir);
        let pipeline = PipelineConfig::full();
        let missing = cache.missing_assets_for_pipeline(set, pipeline);
        if !missing.is_empty() {
            let names: Vec<&str> = missing.iter().map(|a| a.filename).collect();
            return Err(Notice::new(
                "notice-ocr-model-missing",
                &[("names", &names.join(", ")), ("dir", &models_dir.display().to_string())],
            )
            .into());
        }
        let mut cfg = cache.config_for(set).with_pipeline(pipeline);
        // 既定の 1 スレッドだと 1 枚 20 秒ほどかかるので、コア数まで使う
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        cfg.inference = cfg.inference.with_intra_threads(threads);
        let ocr = RapidOcr::new_with_runtime(cfg, &runtime)
            .map_err(|e| Notice::new("notice-ocr-init", &[("error", &format!("{e:#}"))]))?;
        Ok(OcrEngine { ocr })
    }

    /// 範囲 region(画像全体に対する 0〜1)を OCR する。座標は画像全体に対する 0〜1(Python 版 ocr_region)。
    fn ocr_region(&mut self, img: &RgbImage, region: (f64, f64, f64, f64)) -> Result<Vec<OcrBox>> {
        let (w, h) = (img.width() as f64, img.height() as f64);
        let (x0, y0) = ((w * region.0) as u32, (h * region.1) as u32);
        let (x1, y1) = ((w * region.2) as u32, (h * region.3) as u32);
        let crop = imageops::crop_imm(img, x0, y0, x1 - x0, y1 - y0).to_image();
        let out = self
            .ocr
            .run_image(&crop)
            .map_err(|e| Notice::new("notice-ocr-run", &[("error", &format!("{e:#}"))]))?;
        let boxes = out
            .lines
            .iter()
            .map(|line| {
                let xs: Vec<f64> = line.bbox.points.iter().map(|p| p[0] as f64).collect();
                let ys: Vec<f64> = line.bbox.points.iter().map(|p| p[1] as f64).collect();
                let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
                let max = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
                OcrBox {
                    text: line.text.clone(),
                    x0: round_to(region.0 + min(&xs) / w, 4),
                    y0: round_to(region.1 + min(&ys) / h, 4),
                    x1: round_to(region.0 + max(&xs) / w, 4),
                    y1: round_to(region.1 + max(&ys) / h, 4),
                    score: round_to(line.score as f64, 3),
                }
            })
            .collect();
        Ok(boxes)
    }

    /// 見出しだけを読んで画面の種類を決める。WRC の見出しでなければ None。
    fn header_kind(&mut self, frame: &RgbImage) -> Result<Option<Kind>> {
        let norm = to_ocr_size(frame);
        let boxes = self.ocr_region(&norm, HEADER_REGION)?;
        let kind = classify_boxes(&boxes);
        Ok((kind != Kind::Other).then_some(kind))
    }

    /// 非 16:9 の PC 版(試験的)の候補を見出しで試す。中央の最大の 16:9、だめなら左上に寄せた 16:9 の順。
    fn pc_candidate(&mut self, full: &RgbImage) -> Result<Option<(RgbImage, Kind)>> {
        for center in [true, false] {
            let cand = crop_rect(full, center);
            if let Some(kind) = self.header_kind(&cand)? {
                return Ok(Some((cand, kind)));
            }
        }
        Ok(None)
    }

    /// 読む枠を決める。16:9 はそのまま(見出しは見ない)。それ以外は PC 版として候補を試す。
    fn frame_for(&mut self, full: RgbImage) -> Result<Frame> {
        let (w, h) = full.dimensions();
        if is_16_9(w, h) {
            return Ok(Frame { source: source_of(w, h), image: full });
        }
        match self.pc_candidate(&full)? {
            Some((image, _)) => Ok(Frame { image, source: Source::Pc }),
            None => Err(NotWrcAspect { width: w, height: h }.into()),
        }
    }
}

fn open_rgb(path: &Path) -> Result<RgbImage> {
    let img = image::open(path).map_err(|e| {
        Notice::failed("notice-open-image", &[("path", &path.display().to_string())], &Error::new(e))
    })?;
    Ok(img.to_rgb8())
}

impl Reader for OcrEngine {
    fn read_image(&mut self, path: &Path) -> Result<CacheData> {
        let frame = self.frame_for(open_rgb(path)?)?;
        let norm = to_ocr_size(&frame.image);
        let boxes = self.ocr_region(&norm, FULL_REGION)?;
        let strip = left_strip(&norm);
        // 諸元と車名は元の解像度の枠から切り出して読む(縮めると数字を読み違える)
        let kind = classify_boxes(&boxes);
        let (spec_boxes, name_boxes) = if kind == Kind::Vehicle {
            let spec = self.ocr_region(&frame.image, SPEC_REGION)?;
            let name = self.ocr_region(&frame.image, NAME_REGION)?;
            (Some(spec), Some(name))
        } else {
            (None, None)
        };
        let cards = (kind == Kind::Stages).then(|| crate::icons::find_cards(&frame.image, &boxes));
        Ok(CacheData {
            version: CACHE_VERSION,
            boxes,
            left_strip: strip,
            spec_boxes,
            name_boxes,
            source: frame.source,
            weather_icon: (kind == Kind::Service).then(|| crate::icons::icon_pixels(&frame.image)),
            condition_icon: (kind == Kind::Service).then(|| crate::icons::condition_pixels(&frame.image)),
            cards,
        })
    }

    fn quick_header(&mut self, path: &Path) -> Result<Option<Kind>> {
        let full = open_rgb(path)?;
        let (w, h) = full.dimensions();
        if is_16_9(w, h) {
            return self.header_kind(&full);
        }
        Ok(self.pc_candidate(&full)?.map(|(_, kind)| kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shot::CacheEntry;
    use image::Rgb;
    use std::path::PathBuf;

    fn solid(w: u32, h: u32, px: [u8; 3]) -> RgbImage {
        RgbImage::from_pixel(w, h, Rgb(px))
    }

    #[test]
    fn sixteen_nine_detection_allows_one_percent() {
        assert!(is_16_9(1920, 1080));
        assert!(is_16_9(3840, 2160));
        assert!(is_16_9(1280, 720));
        assert!(is_16_9(1930, 1080)); // 約 0.5% ずれ
        assert!(!is_16_9(2560, 1080)); // 21:9
        assert!(!is_16_9(1440, 1080)); // 4:3
        assert!(!is_16_9(1920, 0));
    }

    #[test]
    fn max_16_9_rect_for_wide_and_tall_frames() {
        // 21:9 は高さいっぱいで中央、左上に寄せると x = 0
        assert_eq!(max_16_9_rect(2560, 1080, true), (320, 0, 1920, 1080));
        assert_eq!(max_16_9_rect(2560, 1080, false), (0, 0, 1920, 1080));
        // 4:3 は幅いっぱいで上下が中央
        assert_eq!(max_16_9_rect(1440, 1080, true), (0, 135, 1440, 810));
        // 16:9 はそのまま
        assert_eq!(max_16_9_rect(1920, 1080, true), (0, 0, 1920, 1080));
    }

    #[test]
    fn crop_16_9_returns_the_original_frame_from_a_pillarboxed_image() {
        let mut frame = RgbImage::new(1920, 1080);
        for (x, y, p) in frame.enumerate_pixels_mut() {
            *p = Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8]);
        }
        let mut canvas = solid(2560, 1080, [0, 0, 0]);
        imageops::replace(&mut canvas, &frame, 320, 0);
        assert_eq!(crop_16_9(&canvas), frame);
        assert_eq!(crop_16_9(&frame), frame);
    }

    #[test]
    fn source_is_ps5_only_for_standard_resolutions() {
        assert_eq!(source_of(1920, 1080), Source::Ps5);
        assert_eq!(source_of(3840, 2160), Source::Ps5);
        assert_eq!(source_of(1280, 720), Source::Pc);
    }

    #[test]
    fn left_strip_is_row_mean_of_the_band() {
        let mut img = solid(OCR_WIDTH, OCR_HEIGHT, [0, 0, 0]);
        // 帯の x = 96..111 の各行を (10, 20, 31) にする。平均は整数に切り捨て
        for y in 0..OCR_HEIGHT {
            for x in 96..111 {
                img.put_pixel(x, y, Rgb([10, 20, 31]));
            }
        }
        let strip = left_strip(&img);
        assert_eq!(strip.len(), 1080);
        assert_eq!(strip[0], [10, 20, 31]);
        assert_eq!(strip[1079], [10, 20, 31]);
    }

    /// 検証用の OCR ライブラリとモデルが揃っているとき、その場所を返す。無ければ None(テストは飛ばす)。
    fn ort_and_models() -> Option<(PathBuf, PathBuf)> {
        let lib = std::env::var_os("TITANOKORYS_ORT").map(PathBuf::from);
        let models = std::env::var_os("TITANOKORYS_MODELS")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../models"));
        match lib {
            Some(lib) if models.join("PP-OCRv6_rec_small.onnx").exists() => Some((lib, models)),
            _ => {
                eprintln!("skip: TITANOKORYS_ORT か app/models が無いので OCR のテストを飛ばします");
                None
            }
        }
    }

    #[test]
    fn missing_models_are_reported_before_loading() {
        let Some((lib, _)) = ort_and_models() else { return };
        let dir = tempfile::tempdir().unwrap();
        let err = OcrEngine::new(dir.path(), &lib).err().expect("モデルが無いのでエラー");
        assert!(err.to_string().contains("fetch_ocr_models.sh"), "{err}");
    }

    /// 1 枚でも 16:9 の全体 OCR は 1080p の det が重く(release でも数秒)、10 秒の目安に収まらないので
    /// 通常の cargo test では飛ばす。`cargo test --release -- --ignored ocr::tests::` で確かめる。
    #[test]
    #[ignore = "1080p の全体 OCR を含む。cargo test --release -- --ignored"]
    fn engine_reads_blank_frame_without_boxes() {
        let Some((lib, models)) = ort_and_models() else { return };
        let mut engine = OcrEngine::new(&models, &lib).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let blank = dir.path().join("blank.png");
        solid(320, 180, [0, 0, 0]).save(&blank).unwrap();
        let data = engine.read_image(&blank).unwrap();
        assert!(data.boxes.is_empty());
        assert_eq!(data.left_strip.len(), 1080);
        assert_eq!(data.spec_boxes, None);
        assert_eq!(engine.quick_header(&blank).unwrap(), None);
    }

    /// 見出しの範囲だけを OCR するので、21:9 の作り物画像を WRC として弾けることを確かめる。
    #[test]
    #[ignore = "見出しの OCR を 2 回行う。cargo test --release -- --ignored"]
    fn engine_rejects_wide_frame_without_wrc_header() {
        let Some((lib, models)) = ort_and_models() else { return };
        let mut engine = OcrEngine::new(&models, &lib).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let wide = dir.path().join("wide.png");
        solid(2560, 1080, [0, 0, 0]).save(&wide).unwrap();
        let err = engine.read_image(&wide).expect_err("見出しが無いのでエラー");
        assert!(err.downcast_ref::<NotWrcAspect>().is_some());
        assert_eq!(engine.quick_header(&wide).unwrap(), None);
    }

    /// 箱の比較。文字とスコアは完全に一致、座標は 1.5e-4 まで(試作と Rust の丸め・縮小の差)。
    fn assert_boxes_match(got: &[OcrBox], want: &[OcrBox], what: &str) {
        assert_eq!(got.len(), want.len(), "{what}: 箱の数");
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            let at = format!("{what} の {i} 番目");
            assert_eq!(g.text, w.text, "{at}: 文字");
            assert_eq!(g.score, w.score, "{at}: スコア");
            for (name, a, b) in [("x0", g.x0, w.x0), ("y0", g.y0, w.y0), ("x1", g.x1, w.x1), ("y1", g.y1, w.y1)] {
                assert!((a - b).abs() <= 1.5e-4, "{at}: {name} Rust={a} 試作={b}");
            }
        }
    }

    /// 作者の実データで、Rust の OCR が試作(キャッシュ JSON)と同じ箱を出すかを確かめる。
    /// 1 枚 7 秒ほどかかるので通常は飛ばす。phase ② の最終確認で `cargo test -- --ignored` を使う。
    /// 環境変数: TITANOKORYS_OCR_SHOTS(スクショのフォルダ)、TITANOKORYS_OCR_CACHE(<sha1>.json のフォルダ)、
    /// TITANOKORYS_OCR_LIMIT(比べる枚数。既定 3)。
    #[test]
    #[ignore = "実データの OCR は遅い。phase ② の最終確認で cargo test -- --ignored"]
    fn real_screenshots_match_the_spike_cache() {
        let Some((lib, models)) = ort_and_models() else { return };
        let (Some(shots), Some(cache)) = (
            std::env::var_os("TITANOKORYS_OCR_SHOTS").map(PathBuf::from),
            std::env::var_os("TITANOKORYS_OCR_CACHE").map(PathBuf::from),
        ) else {
            eprintln!("skip: TITANOKORYS_OCR_SHOTS / TITANOKORYS_OCR_CACHE が無いので飛ばします");
            return;
        };
        let limit: usize = std::env::var("TITANOKORYS_OCR_LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&shots)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
            .collect();
        paths.sort();
        let mut engine = OcrEngine::new(&models, &lib).unwrap();
        let mut compared = 0;
        for p in paths.iter().take(limit) {
            let sha = crate::shot::sha1_file(p).unwrap();
            let want = crate::shot::load_cache(&cache.join(format!("{sha}.json"))).and_then(CacheEntry::into_data);
            let Some(want) = want else {
                eprintln!("skip: {} の試作のキャッシュが無い", p.display());
                continue;
            };
            let got = engine.read_image(p).unwrap();
            assert_boxes_match(&got.boxes, &want.boxes, &p.display().to_string());
            assert_eq!(got.left_strip, want.left_strip, "{}", p.display());
            compared += 1;
        }
        assert!(compared > 0, "比べられる画像が無い");
    }
}
