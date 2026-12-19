//! 取り込みの流れ(設計書 3.):取り込み元から新しい画像を選んでコピー → 画像を読む(キャッシュ優先、無ければ OCR)
//! → 1 走 1 行にまとめる → DB に保存 → 報告。確認用のコマンド(titanokorys-cli)と、後の取り込み画面が使う。
//! OCR は trait Reader の後ろに隠し、必要になったときに初めて作る。キャッシュが全部あれば OCR も ONNX Runtime も使わない。
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use rusqlite::Connection;
use serde::Serialize;

use crate::cars::load_car_table;
use crate::images;
use crate::import_state::{count_new, Counts};
use crate::notice::Notice;
use crate::master::{self, MasterFiles};
use crate::ocr::{Capture, NotWrcAspect, OcrEngine, Reader};
use crate::runs::{build_runs, collect_vehicles, Run};
use crate::screens::results::parse_results;
use crate::screens::service::parse_service;
use crate::screens::{classify, classify_boxes, Kind};
use crate::icons;
use crate::shot::{self, CacheData, CacheEntry, Shot};
use crate::store::{run_key, save_runs, update_car_specs};

/// OCR のキャッシュのフォルダ(data_dir の下)。
const CACHE_DIR: &str = "ocr_cache";
/// 前回の撮り方(ocr::Capture)を覚えるファイル(data_dir の下)。次の取り込みでは、これを先に試す。
pub const CAPTURE_FILE: &str = "capture.json";

/// 取り込みに使う場所。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// アプリのデータ(screenshots/、ocr_cache/、wrc.db)
    pub data_dir: PathBuf,
    /// OCR のモデル(app/models など)
    pub models_dir: PathBuf,
    /// 公式の ONNX Runtime のライブラリ(libonnxruntime.so など)
    pub ort_lib: PathBuf,
    /// マスタの CSV(stages.csv / cars.csv / car_specs.csv)のフォルダ
    pub master_dir: PathBuf,
}

/// 取り込みを途中で止めた(cancel が立った)。ここまでのキャッシュは残り、DB は変えない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

impl fmt::Display for Cancelled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "取り込みを中止しました")
    }
}

impl std::error::Error for Cancelled {}

/// 取り込みの進み具合。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// 取り込み元の候補を 1 つずつ調べている(WRC のフォルダの外では見出しを読む)。
    Scanning { done: usize, total: usize },
    /// アプリの画像を 1 枚読んだ。kind と stage は読み終わってから分かる。
    Reading {
        done: usize,
        total: usize,
        file: String,
        kind: Kind,
        /// サービスエリア・結果画面でのステージ名。分からなければ None。
        stage: Option<String>,
    },
}

/// OCR の入口の作り方。OCR が要るのは、キャッシュの無い画像が出たときだけ。作るのは最初の 1 回だけ。
/// 作れなかったときはその理由を覚えて、以後は作り直さない(候補ごとに試さない)。
pub struct Readers<'a> {
    make: Box<dyn FnMut() -> Result<Box<dyn Reader>> + 'a>,
    reader: Option<Box<dyn Reader>>,
    failed: Option<Notice>,
    /// 撮り方を覚えるファイルと、作ったときに読んだ値
    capture_file: Option<PathBuf>,
    loaded: Option<Capture>,
}

impl<'a> Readers<'a> {
    /// 任意の作り方(テストでは fake の Reader を返す)。
    pub fn new(make: impl FnMut() -> Result<Box<dyn Reader>> + 'a) -> Self {
        Readers { make: Box::new(make), reader: None, failed: None, capture_file: None, loaded: None }
    }

    /// 公式の ONNX Runtime と OCR のモデルで作る(rapidocr-core)。
    pub fn ocr(models_dir: &'a Path, ort_lib: &'a Path) -> Self {
        Self::new(move || {
            if !ort_lib.is_file() {
                return Err(Notice::new("notice-ort-missing", &[("path", &ort_lib.display().to_string())]).into());
            }
            let engine: Box<dyn Reader> = Box::new(OcrEngine::new(models_dir, ort_lib)?);
            Ok(engine)
        })
    }

    /// 撮り方を覚えるファイル。作るときに読んで Reader に教え、save_capture で書く。
    fn use_capture_file(&mut self, path: PathBuf) {
        self.capture_file = Some(path);
    }

    /// 撮り方が前回から変わっていたら書く(OCR を作っていなければ何もしない)。書けなくても取り込みは続ける。
    fn save_capture(&mut self) {
        let (Some(path), Some(reader)) = (&self.capture_file, &self.reader) else { return };
        let now = reader.capture();
        if now.is_some() && now != self.loaded {
            if let Ok(text) = serde_json::to_string(&now) {
                if fs::write(path, text).is_ok() {
                    self.loaded = now;
                }
            }
        }
    }

    /// 作って返す。作れなければエラー(取り込みを止める)。一度作れなかったら、作り直さずに同じ理由を返す。
    fn reader(&mut self) -> Result<&mut dyn Reader> {
        if let Some(why) = &self.failed {
            return Err(not_ready(why.clone()).into());
        }
        if self.reader.is_none() {
            match (self.make)() {
                Ok(mut r) => {
                    self.loaded = self.capture_file.as_deref().and_then(load_capture);
                    r.set_capture(self.loaded);
                    self.reader = Some(r);
                }
                Err(e) => {
                    let why = Notice::of(&e);
                    self.failed = Some(why.clone());
                    return Err(not_ready(why).into());
                }
            }
        }
        match self.reader.as_deref_mut() {
            Some(r) => Ok(r),
            None => Err(Notice::new("err-internal", &[]).into()),
        }
    }
}

/// 覚えた撮り方を読む。無い・壊れているときは None。
pub fn load_capture(path: &Path) -> Option<Capture> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// OCR を準備できなかったときの注意(原因を入れる)。
fn not_ready(why: Notice) -> Notice {
    Notice::new("notice-ocr-not-ready", &[]).with("error", why)
}

/// 取り込みの結果。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// 取り込み元から新しくコピーした画像
    pub copied: usize,
    /// 取り込み元にあったが、アプリに中身の同じものが既にあった画像
    pub known: usize,
    /// 取り込み元で WRC の画面でないと分かった画像(読めなかった画像を含む)
    pub skipped_non_wrc: usize,
    /// 読んだ画像の数(中身で重複を除いた後)
    pub images: usize,
    /// キャッシュが無くて OCR で読んだ画像
    pub ocr_read: usize,
    /// WRC の大きさ(16:9 など)として読めなかった画像
    pub unsupported_aspect: usize,
    /// 今回新しく入った走行
    pub added_runs: Vec<RunSummary>,
    pub updated_runs: usize,
    pub removed_runs: usize,
    /// スクショから作れなくなったが、メモがあるので残した走行
    pub stale_runs: usize,
    /// 追加された走行のうち、同じステージ・車で一番速いもの(その車で初めての走行も含む)
    pub pb_updates: usize,
    /// 諸元の値が変わった車の数
    pub cars_updated: usize,
    pub warnings: Vec<Notice>,
    pub time_warnings: Vec<Notice>,
}

/// 新しく入った走行の要約(報告に出す分)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunSummary {
    pub run_key: String,
    pub taken_at: String,
    pub stage: String,
    pub car: String,
    pub time: String,
    pub retired: bool,
    /// 同じステージ・車で一番速い走行か(自己ベスト更新)
    pub pb_update: bool,
}

/// 取り込み元(src_dir)から新しい画像を選んでアプリのデータにコピーし、読んで DB に保存する。
/// src_dir が None なら、アプリのデータの画像だけを読む。cancel が立ったら Cancelled で止まる(DB は変えない)。
pub fn ingest(
    paths: &Paths,
    con: &Connection,
    src_dir: Option<&Path>,
    readers: &mut Readers,
    mut progress: impl FnMut(Progress),
    cancel: &AtomicBool,
) -> Result<Report> {
    let mut report = Report::default();
    fs::create_dir_all(paths.data_dir.join(CACHE_DIR))?;
    readers.use_capture_file(paths.data_dir.join(CAPTURE_FILE));
    if let Some(src) = src_dir {
        import_new(&paths.data_dir, con, src, readers, &mut report, &mut progress, cancel)?;
    }
    let shots = read_shots(&paths.data_dir, readers, &mut report, &mut progress, cancel)?;
    readers.save_capture();
    report.images = shots.len();

    let files = MasterFiles::in_dir(&paths.master_dir);
    let table = load_car_table(&files.cars)?;
    let (runs, build_warnings) = build_runs(&shots, &table);
    let (vehicles, vehicle_warnings) = collect_vehicles(&shots, &table);
    report.warnings.extend(build_warnings);
    report.warnings.extend(vehicle_warnings);

    master::sync(con, &files)?;
    let saved = save_runs(con, &runs)?;
    report.updated_runs = saved.updated;
    report.removed_runs = saved.removed;
    report.stale_runs = saved.stale_kept;
    let pb_keys = pb_update_keys(con, &saved.added_keys)?;
    report.pb_updates = pb_keys.len();
    let by_key: HashMap<String, &Run> = runs.iter().map(|r| (run_key(r), r)).collect();
    report.added_runs = saved
        .added_keys
        .iter()
        .filter_map(|key| by_key.get(key).map(|run| summarize(key, run, pb_keys.contains(key))))
        .collect();
    report.cars_updated = update_car_specs(con, &vehicles)?;
    Ok(report)
}

/// 取り込み元の WRC の画像を選んでコピーする(images::scan → copy_into)。
/// 見出しを調べる必要がある画像(WRC のフォルダの外)だけ、OCR の準備をする。
/// 候補ごとに進み具合を出し、cancel が立ったら Cancelled で止まる(コピーはしない・DB は変えない)。
fn import_new(
    data_dir: &Path,
    con: &Connection,
    src: &Path,
    readers: &mut Readers,
    report: &mut Report,
    progress: &mut dyn FnMut(Progress),
    cancel: &AtomicBool,
) -> Result<()> {
    let mut failure: Option<anyhow::Error> = None;
    let scanned = images::scan(
        src,
        data_dir,
        con,
        cancel,
        |done, total| progress(Progress::Scanning { done, total }),
        |path| {
            let reader = match readers.reader() {
                Ok(r) => r,
                Err(e) => {
                    failure.get_or_insert(e);
                    return None;
                }
            };
            match reader.quick_header(path) {
                Ok(Some(_)) => Some(true),
                Ok(None) => Some(false),
                Err(e) => {
                    report.warnings.push(Notice::failed("notice-heading", &[("name", file_name(path).as_str())], &e));
                    None
                }
            }
        },
    )?;
    let Some(scan) = scanned else {
        return Err(Cancelled.into());
    };
    if let Some(e) = failure {
        return Err(e);
    }
    report.known = scan.known;
    report.skipped_non_wrc = scan.skipped;
    report.warnings.extend(scan.warnings);
    if cancel.load(Ordering::Relaxed) {
        return Err(Cancelled.into());
    }
    let copied = images::copy_into(&scan.new, data_dir);
    report.copied = copied.dests.len();
    report.skipped_non_wrc += copied.failures.len();
    report.warnings.extend(copied.failures);
    Ok(())
}

/// アプリの screenshots の画像を読んで Shot にする。中身(sha1)で重複を除く(先に見つけたほうを残す)。
/// キャッシュが無い画像だけ OCR する。WRC の大きさでない・読めなかった画像は report に数えて飛ばす。
/// progress は 1 枚ごとに呼ぶ(読めなかった画像は Kind::Other)。cancel が立ったら Cancelled で止まる。
pub fn read_shots(
    data_dir: &Path,
    readers: &mut Readers,
    report: &mut Report,
    progress: &mut dyn FnMut(Progress),
    cancel: &AtomicBool,
) -> Result<Vec<Shot>> {
    let images = unique_images(data_dir, report);
    let total = images.len();
    let mut shots = Vec::with_capacity(total);
    for (i, (path, sha)) in images.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        let name = file_name(path);
        match cached_or_read(data_dir, path, sha, readers, report)? {
            Some(data) => {
                let shot = to_shot(path, data, report);
                let kind = classify(&shot);
                let stage = stage_of(&shot, kind);
                progress(Progress::Reading { done: i + 1, total, file: name, kind, stage });
                shots.push(shot);
            }
            None => progress(Progress::Reading { done: i + 1, total, file: name, kind: Kind::Other, stage: None }),
        }
    }
    Ok(shots)
}

/// アプリの screenshots の画像を中身で 1 枚にする。読めなかったものは注意に入れて飛ばす。
fn unique_images(data_dir: &Path, report: &mut Report) -> Vec<(PathBuf, String)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for path in images::stored_images(data_dir) {
        match shot::sha1_file(&path) {
            Ok(sha) => {
                if seen.insert(sha.clone()) {
                    out.push((path, sha));
                }
            }
            Err(e) => report.warnings.push(Notice::new(
                "notice-read",
                &[("name", file_name(&path).as_str()), ("error", e.to_string().as_str())],
            )),
        }
    }
    out
}

/// キャッシュを読む。無ければ OCR して書く。Err は取り込みを止める(OCR を準備できない)。
/// 読めなかった画像は None にして report に数える。
fn cached_or_read(
    data_dir: &Path,
    path: &Path,
    sha: &str,
    readers: &mut Readers,
    report: &mut Report,
) -> Result<Option<CacheData>> {
    let cache = data_dir.join(CACHE_DIR).join(format!("{sha}.json"));
    match shot::load_cache(&cache) {
        // PC の画像で枠の無いキャッシュは、窓を撮った画像の枠を探す前のもの。読み直す
        Some(CacheEntry::Data(data)) if data.source == shot::Source::Pc && data.frame.is_none() => {}
        Some(CacheEntry::Data(mut data)) => {
            // 0.1.0 のキャッシュにはアイコンの画素が無い。画像から足して覚える(OCR はしない)
            if add_icons(&mut data, path) {
                shot::save_cache(&cache, &data)?;
            }
            return Ok(Some(data));
        }
        Some(CacheEntry::Unsupported) => {
            report.unsupported_aspect += 1;
            return Ok(None);
        }
        None => {}
    }
    let reader = readers.reader()?;
    match reader.read_image(path) {
        Ok(data) => {
            shot::save_cache(&cache, &data)?;
            report.ocr_read += 1;
            Ok(Some(data))
        }
        Err(e) if e.downcast_ref::<NotWrcAspect>().is_some() => {
            // 次の取り込みで読み直さないように、大きさが WRC でないと覚える
            shot::save_unsupported(&cache)?;
            report.unsupported_aspect += 1;
            Ok(None)
        }
        Err(e) => {
            report.warnings.push(Notice::failed("notice-read", &[("name", file_name(path).as_str())], &e));
            Ok(None)
        }
    }
}

/// キャッシュに無いアイコンの画素を画像から足す。足したら true。
/// アイコンは補助の情報なので、画像を開けなければ空で覚えて(次から開かない)、注意は出さない。
fn add_icons(data: &mut CacheData, path: &Path) -> bool {
    match classify_boxes(&data.boxes) {
        Kind::Service if data.weather_icon.is_none() || data.condition_icon.is_none() => {
            let read = icons::with_frame(path, data.frame, |f| (icons::icon_pixels(f), icons::condition_pixels(f)));
            let (weather, condition) = read.ok().flatten().unwrap_or_default();
            data.weather_icon = Some(weather);
            data.condition_icon = Some(condition);
            true
        }
        Kind::Stages if data.cards.is_none() => {
            let boxes = &data.boxes;
            data.cards = Some(icons::with_frame(path, data.frame, |f| icons::find_cards(f, boxes)).ok().flatten().unwrap_or_default());
            true
        }
        _ => false,
    }
}

/// キャッシュの中身から Shot を作る。撮影時刻の注意も集める。
fn to_shot(path: &Path, data: CacheData, report: &mut Report) -> Shot {
    let name = file_name(path);
    let (taken_at, time_source) = shot::taken_at(path);
    if let Some(w) = shot::time_warning(&taken_at, time_source) {
        report.time_warnings.push(w.with_name(&name));
    }
    Shot {
        name,
        taken_at,
        boxes: data.boxes,
        left_strip: data.left_strip,
        spec_boxes: data.spec_boxes.unwrap_or_default(),
        name_boxes: data.name_boxes.unwrap_or_default(),
        source: data.source,
        weather_icon: data.weather_icon.unwrap_or_default(),
        condition_icon: data.condition_icon.unwrap_or_default(),
        cards: data.cards.unwrap_or_default(),
    }
}

/// 進み具合に出すステージ名(サービスエリアと結果画面だけ)。
fn stage_of(shot: &Shot, kind: Kind) -> Option<String> {
    match kind {
        Kind::Service => parse_service(shot).stage,
        Kind::Standings | Kind::Splits => Some(parse_results(shot, None).stage).filter(|s| !s.is_empty()),
        _ => None,
    }
}

/// 追加された走行のうち、同じステージ・車で一番速いもの(run_key の集合)。同じ時間の他の走行があれば入れない。
/// 比べる相手は DB の中の走行(CSV から取り込んだ過去の記録も含む。リタイアと今の走行の外は除く)。
fn pb_update_keys(con: &Connection, keys: &[String]) -> Result<HashSet<String>> {
    let mut stmt = con.prepare(
        "SELECT COUNT(*) FROM runs r
         WHERE r.run_key = ?1 AND r.retired = 0 AND r.time_ms IS NOT NULL AND NOT EXISTS (
           SELECT 1 FROM runs o
           WHERE o.stage_id = r.stage_id AND o.car_id IS r.car_id AND o.id <> r.id
             AND o.retired = 0 AND o.stale = 0 AND o.time_ms IS NOT NULL AND o.time_ms <= r.time_ms)",
    )?;
    let mut out = HashSet::new();
    for key in keys {
        let count: i64 = stmt.query_row([key], |r| r.get(0))?;
        if count > 0 {
            out.insert(key.clone());
        }
    }
    Ok(out)
}

fn summarize(key: &str, run: &Run, pb_update: bool) -> RunSummary {
    RunSummary {
        run_key: key.to_string(),
        taken_at: run.taken_at.clone(),
        stage: run.stage.clone(),
        car: run.car.clone(),
        time: run.time.clone(),
        retired: run.retired,
        pb_update,
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// 取り込み元の新しい画像を数える(import_state::count_new)。見出しを読む必要があるときだけ、
/// 同じ Readers で OCR を準備する。準備できなければ Err(理由)。cancel が立ったら None。
pub fn count_with_readers(
    folder: &Path,
    data_dir: &Path,
    con: &Connection,
    readers: &mut Readers,
    cancel: &AtomicBool,
) -> Result<Option<Counts>> {
    let mut failure: Option<anyhow::Error> = None;
    readers.use_capture_file(data_dir.join(CAPTURE_FILE));
    let counts = count_new(
        folder,
        data_dir,
        con,
        |path| match readers.reader() {
            Ok(reader) => match reader.quick_header(path) {
                Ok(Some(_)) => Some(true),
                Ok(None) => Some(false),
                Err(_) => None,
            },
            Err(e) => {
                failure.get_or_insert(e);
                None
            }
        },
        cancel,
    )?;
    readers.save_capture();
    match failure {
        Some(e) => Err(e),
        None => Ok(counts),
    }
}
