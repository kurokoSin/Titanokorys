//! 取り込み画面の殻(設計書 3.)。状態(ImportStatus)は AppState の Import に持ち、取り込み・数え直しは別スレッドで動かす。
//! 中身は core(ingest・import_state・images・job_gate)にある。ここはコマンド・スレッドの起動・画面へのイベントだけ。
//! 仕事(取り込み・ペースノート・数え直し)は core の JobGate で 1 つずつにする。後始末は Drop(ImportEnd・PacenoteEnd)で行い、
//! 途中で落ちても、状態を直してゲートを離し、取り込み完了・ペースノート完了のイベントを必ず送る。
//! 取り込み中に画面を移っても処理は続く(状態は Import にあり、/import を開き直すと進み具合が出る)。
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::Result;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use titanokorys_core::db;
use titanokorys_core::images;
use titanokorys_core::i18n::{self, Tr};
use titanokorys_core::import_state::{ImportStatus, PacenoteRunning, Phase, RunningInfo};
use titanokorys_core::import_watch::{FolderWatch, Generation};
use titanokorys_core::ingest::{self, Paths, Progress, Readers, Report};
use titanokorys_core::job_gate::{busy, internal, request_recount, run_job, JobGate, JobGuard, JobKind};
use titanokorys_core::notice::Notice;
use titanokorys_core::pacenotes::{PacenoteJob, WebFetcher};
use titanokorys_core::settings::{Lang, Settings};
use titanokorys_core::web::import::kind_label;

use crate::AppState;

/// アプリのデータの中の DB のファイル名。
pub const DB_FILE: &str = "wrc.db";
/// 進み具合のイベントの間隔の下限(10 回/秒まで)。
const EVENT_INTERVAL: Duration = Duration::from_millis(100);
/// 数えているものを止めて、取り込み・ペースノートを始めるまで待つ時間。
const PREEMPT_WAIT: Duration = Duration::from_secs(3);

/// 取り込みの状態。AppState に持ち、画面の表示と取り込み・数え直しのスレッドで共有する。
pub struct Import {
    /// 画面に出す状態。ロックの中では重い処理をしない。
    status: Mutex<ImportStatus>,
    /// 取り込みを止める合図(止めるボタン)
    cancel: Arc<AtomicBool>,
    /// 仕事(取り込み・ペースノート・数え直し)を 1 つずつにする合図
    gate: JobGate,
    /// OCR のモデルのフォルダ(OCR が要るときだけ使う)
    models_dir: PathBuf,
    /// 公式の ONNX Runtime のライブラリ(OCR が要るときだけ使う)
    ort_lib: PathBuf,
    /// フォルダの見張り(自動検知がオンのときだけ。見張りは 1 つだけ)
    watch: Mutex<Option<FolderWatch>>,
    /// 見張りの世代。見張りを始める・止めるたびに進め、古い見張りの通知を捨てる
    watch_gen: Generation,
    /// 次の数え直しのあとで画面を描き直す(フォルダを選んだあと、見張りの数え直しで描き直すため)
    reload_next: AtomicBool,
    /// ペースノートの取り込みを止める合図(止めるボタン)
    pacenote_cancel: Arc<AtomicBool>,
}

impl Import {
    pub fn new(settings: &Settings, models_dir: PathBuf, ort_lib: PathBuf) -> Self {
        let status = ImportStatus {
            folder: settings.last_import_dir.clone(),
            auto_detect: settings.auto_detect,
            ..ImportStatus::default()
        };
        Import {
            status: Mutex::new(status),
            cancel: Arc::new(AtomicBool::new(false)),
            gate: JobGate::default(),
            models_dir,
            ort_lib,
            watch: Mutex::new(None),
            watch_gen: Generation::default(),
            reload_next: AtomicBool::new(false),
            pacenote_cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 画面に出す状態。フォルダが今あるか・WRC のフォルダがあるかを、今の値にして返す。
    pub fn snapshot(&self) -> ImportStatus {
        let mut s = self.lock();
        refresh(&mut s);
        s.clone()
    }

    fn lock(&self) -> MutexGuard<'_, ImportStatus> {
        self.status.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// フォルダの有無と WRC のフォルダの有無を、今の DB の外の状態から決め直す(軽い処理だけ)。
fn refresh(s: &mut ImportStatus) {
    let folder = s.folder.as_deref().map(Path::new);
    s.folder_exists = folder.is_some_and(|f| f.is_dir());
    s.has_wrc_folder = s.folder_exists && folder.and_then(images::wrc_folder).is_some();
}

/// 注意を画面の文にする(設定の言語。画面を開き直したあとも、言語を変えたら変わる)。
fn text(app: &AppHandle, notice: &Notice) -> String {
    notice.text(Tr(lang_of(app)))
}

fn lang_of(app: &AppHandle) -> Lang {
    app.state::<AppState>().settings.lock().unwrap_or_else(|e| e.into_inner()).lang.unwrap_or_else(i18n::default_lang)
}

/// 取り込みの終わりを画面に伝える(成功も、止めた・失敗したときも)。
#[derive(Serialize, Clone)]
struct DonePayload {
    ok: bool,
    error: Option<String>,
}

/// 進み具合のイベント(import-progress)。kind は画面の名前(kind_label)。
#[derive(Serialize, Clone)]
struct ProgressEvent {
    scanning: bool,
    done: usize,
    total: usize,
    kind: Option<String>,
    stage: Option<String>,
}

/// 進み具合の送り方: 間隔の下限まで送らない。最後の 1 回は必ず送る。
#[derive(Default)]
struct Throttle {
    last: Option<Instant>,
}

impl Throttle {
    fn due(&mut self, now: Instant, last_of_all: bool) -> bool {
        let due = last_of_all || self.last.is_none_or(|t| now.duration_since(t) >= EVENT_INTERVAL);
        if due {
            self.last = Some(now);
        }
        due
    }
}

/// OCR のモデルと ONNX Runtime の場所。開発中はリポジトリの app/models、配布版は resources の中。
/// 環境変数 TITANOKORYS_MODELS・TITANOKORYS_ORT は開発版(debug ビルド)でだけ見る。配布版では、
/// 使う人の環境の変数で読み込む物を変えられないようにするため。
pub fn ocr_paths(resource_dir: PathBuf) -> (PathBuf, PathBuf) {
    let dev = cfg!(debug_assertions);
    let dev_models = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../models");
    let models = match dev_env("TITANOKORYS_MODELS") {
        Some(path) if dev => path,
        _ if dev && dev_models.exists() => dev_models,
        _ => resource_dir.join("models"),
    };
    let lib_name = if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" };
    let ort = dev_env("TITANOKORYS_ORT")
        .filter(|_| dev)
        .unwrap_or_else(|| resource_dir.join("onnxruntime").join(lib_name));
    (models, ort)
}

/// 空でない環境変数の値(無ければ None)。
fn dev_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// 重い準備(仕事の取得の待ちなど)を、画面のやり取りを止めないよう別スレッドで行い、結果を待つ。
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    match tauri::async_runtime::spawn_blocking(work).await {
        Ok(result) => result,
        Err(e) => Err(e.to_string()),
    }
}

/// 起動時: 自動検知がオンなら見張りを始める(始めたときに数える)。
pub fn on_startup(app: &AppHandle) {
    ensure_watch(app);
}

/// /import を開いたとき: 自動検知がオンなら数える(見張りを始めたときは、その中で数える)。
pub fn on_page_open(app: &AppHandle) {
    let auto = app.state::<AppState>().import.lock().auto_detect;
    if auto && !ensure_watch(app) {
        spawn_recount(app);
    }
}

/// 見張りを今の取り込み元に合わせる(自動検知がオフなら何もしない)。新しく見張りを始めたら true。
/// 始めた見張りは、見つかった時点(フォルダが今あれば直ぐ)で数える。
fn ensure_watch(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    let folder = {
        let s = state.import.lock();
        if !s.auto_detect {
            return false;
        }
        match &s.folder {
            Some(f) => PathBuf::from(f),
            None => return false,
        }
    };
    let mut slot = state.import.watch.lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref().is_some_and(|w| w.folder() == folder.as_path()) {
        return false;
    }
    let handle = app.clone();
    // 古い見張りは、新しい見張りが世代を進めた時点で通知を出さなくなる
    *slot = Some(FolderWatch::start(folder, state.import.watch_gen.clone(), move || on_watch_tick(&handle)));
    true
}

/// 見張りの通知で数え直す。フォルダを選んだあとなら、ここで画面も描き直す。
fn on_watch_tick(app: &AppHandle) {
    if let Err(notice) = request_count(app) {
        remember_error(app, notice);
    }
    if app.state::<AppState>().import.reload_next.swap(false, Ordering::SeqCst) {
        reload_page(app);
    }
}

fn spawn_recount(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(notice) = request_count(&app) {
            remember_error(&app, notice);
        }
    });
}

/// 数え直しを頼む。動いていなければ今数える。動いていれば、終わったあと 1 回だけやり直す。
/// 取り込み・ペースノートの最中は飛ばす(取り込みの終わりに数える)。数えられなかった理由は Err で返す。
fn request_count(app: &AppHandle) -> Result<(), Notice> {
    let gate = app.state::<AppState>().import.gate.clone();
    request_recount(&gate, |cancel| count_round(app, cancel)).map(|_| ())
}

/// 数えの 1 回分。フォルダは、この回の始めに読む(フォルダを変えたあとの数えは新しいフォルダを数える)。
/// 止める合図(cancel)が立ったら何も覚えず、件数も変えない。
fn count_round(app: &AppHandle, cancel: &AtomicBool) -> Result<()> {
    let state = app.state::<AppState>();
    let folder = {
        let mut s = state.import.lock();
        refresh(&mut s);
        s.folder.clone()
    };
    let Some(folder) = folder else {
        return Ok(());
    };
    let con = db::connect(&state.data_dir.join(DB_FILE))?;
    let mut readers = Readers::ocr(&state.import.models_dir, &state.import.ort_lib);
    if let Some(counts) = ingest::count_with_readers(Path::new(&folder), &state.data_dir, &con, &mut readers, cancel)? {
        state.import.lock().counts = Some(counts);
        let _ = app.emit("import-counts", counts);
    }
    Ok(())
}

/// 数えられなかった理由を画面の注意に残す(次に取り込みを始めるか、フォルダを選ぶまで出る)。
fn remember_error(app: &AppHandle, notice: Notice) {
    app.state::<AppState>().import.lock().error = Some(notice);
}

/// 数えてから画面を描き直す(フォルダを変えた・WRC のフォルダを作ったあと)。
fn recount_and_reload(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(notice) = request_count(&app) {
            remember_error(&app, notice);
        }
        reload_page(&app);
    });
}

/// 取り込みの画面を描き直す。取り込みの画面を見ているときだけ(ほかの画面は描き直さない)。
fn reload_page(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.eval("if(location.pathname==='/import')location.reload()");
    }
}

/// スクショの取り込み・ペースノートの取り込みが動いていれば、フォルダを変えたりペースノートを始めたりできない。
/// 数えているだけなら止めて譲ってもらえるので、ここでは数えは含めない。
fn ensure_not_importing(app: &AppHandle) -> Result<(), Notice> {
    match app.state::<AppState>().import.gate.current() {
        Some(JobKind::Import | JobKind::Pacenotes) => Err(busy()),
        _ => Ok(()),
    }
}

/// 画面の状態を返す。自動検知がオンなら見張りを今のフォルダに合わせる(メニューの印のため)。
#[tauri::command]
pub fn import_status(app: AppHandle) -> ImportStatus {
    ensure_watch(&app);
    app.state::<AppState>().import.snapshot()
}

/// フォルダを選ぶ(ダイアログ)。設定に保存するのは取り込みに成功したときだけ。
/// 取り込み・ペースノートの最中は、フォルダを変えられない(BUSY_MESSAGE を返す)。
#[tauri::command]
pub fn choose_folder(app: AppHandle) -> Result<(), String> {
    ensure_not_importing(&app).map_err(|n| text(&app, &n))?;
    let handle = app.clone();
    app.dialog().file().pick_folder(move |picked| {
        let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
            return;
        };
        // ダイアログを開いているあいだに仕事が始まったら、フォルダは変えず理由を出す
        if ensure_not_importing(&handle).is_err() {
            remember_error(&handle, busy());
            reload_page(&handle);
            return;
        }
        let state = handle.state::<AppState>();
        {
            let mut s = state.import.lock();
            s.folder = Some(path.to_string_lossy().into_owned());
            s.counts = None;
            s.error = None;
        }
        // 数えている最中なら止めて、新しいフォルダを数え直す
        state.import.gate.cancel_counts();
        // 見張りを付け替えると、その見張りが数えて画面を描き直す。付け替えなければ自分で数えて描き直す
        state.import.reload_next.store(true, Ordering::SeqCst);
        if !ensure_watch(&handle) {
            state.import.reload_next.store(false, Ordering::SeqCst);
            recount_and_reload(&handle);
        }
    });
    Ok(())
}

/// 自動検知のトグル。先に設定へ保存し、保存できたときだけ今の状態を変える(保存できなければ何も変えず Err)。
/// オンなら数え、オフなら見張りを止めて件数を消し、「新しい画像を探す」に戻す。
#[tauri::command]
pub fn set_auto_detect(app: AppHandle, enabled: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    // 注意の文は設定の言語で作るので、設定のロックを離してから作る(同じロックを二度取らない)
    let saved = {
        let mut settings = state.settings.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = settings.clone();
        next.auto_detect = enabled;
        next.save(&state.settings_path).map(|()| *settings = next).map_err(|e| Notice::failed("notice-settings-save", &[], &e))
    };
    saved.map_err(|n| text(&app, &n))?;
    state.import.lock().auto_detect = enabled;
    if enabled {
        if !ensure_watch(&app) {
            spawn_recount(&app);
        }
    } else {
        // オフのあいだは何も見張らない。止めた見張りの通知も捨てる(世代を進める)
        *state.import.watch.lock().unwrap_or_else(|e| e.into_inner()) = None;
        state.import.watch_gen.advance();
        state.import.lock().counts = None;
        reload_page(&app);
    }
    Ok(())
}

/// 「新しい画像を探す」(自動検知がオフのとき)。数えられなかった理由は、画面の注意として返す。
/// 見張りを始めたときは、見張りの数え直しに任せる。
#[tauri::command]
pub async fn count_now(app: AppHandle) -> Result<(), String> {
    if ensure_watch(&app) {
        return Ok(());
    }
    blocking(move || request_count(&app).map_err(|n| text(&app, &n))).await
}

/// 取り込みを始める。数えているものがあれば止めて譲ってもらう。別の取り込み・ペースノートが動いていれば Err。
/// 進み具合は import-progress で送る。
#[tauri::command]
pub async fn start_import(app: AppHandle) -> Result<(), String> {
    blocking(move || start_import_now(&app).map_err(|n| text(&app, &n))).await
}

fn start_import_now(app: &AppHandle) -> Result<(), Notice> {
    let state = app.state::<AppState>();
    let folder = state.import.lock().folder.clone().ok_or_else(|| Notice::new("import-need-folder", &[]))?;
    if !Path::new(&folder).is_dir() {
        return Err(Notice::new("import-err-folder-missing", &[("folder", folder.as_str())]));
    }
    let job = state.import.gate.start_preempting_counts(JobKind::Import, PREEMPT_WAIT).ok_or_else(busy)?;
    state.import.cancel.store(false, Ordering::SeqCst);
    {
        let mut s = state.import.lock();
        s.error = None;
        s.running = Some(RunningInfo { phase: Phase::Scanning, done: 0, total: 0, file: None, kind: None, stage: None });
    }
    let app = app.clone();
    std::thread::spawn(move || run_import(app, PathBuf::from(folder), job));
    Ok(())
}

/// 止めるボタン。今の 1 枚が終わったところで止まる(DB は変えない)。
#[tauri::command]
pub fn cancel_import(app: AppHandle) {
    app.state::<AppState>().import.cancel.store(true, Ordering::SeqCst);
}

/// 「EA SPORTS WRC」フォルダを作って開く。以後はその中だけを見る。
#[tauri::command]
pub fn create_wrc_folder(app: AppHandle) -> Result<(), String> {
    let folder = app.state::<AppState>().import.lock().folder.clone().ok_or_else(|| Notice::new("import-need-folder", &[]));
    let folder = folder.map_err(|n| text(&app, &n))?;
    let wrc = images::create_wrc_folder(Path::new(&folder))
        .map_err(|e| text(&app, &Notice::failed("import-wrc-folder-failed", &[], &e)))?;
    app.opener()
        .open_path(wrc.to_string_lossy(), None::<&str>)
        .map_err(|e| text(&app, &Notice::new("import-open-failed", &[("error", &e.to_string())])))?;
    app.state::<AppState>().import.lock().has_wrc_folder = true;
    recount_and_reload(&app);
    Ok(())
}

/// 取り込みの後始末(RAII)。正常に終わっても、途中で落ちても、状態を直し、ゲートを離し、import-done を送る。
/// 結果は outcome に入れる(入っていなければ内部のエラーとして扱う)。
struct ImportEnd {
    app: AppHandle,
    folder: PathBuf,
    outcome: Option<Result<Report, Notice>>,
    job: Option<JobGuard>,
}

impl Drop for ImportEnd {
    fn drop(&mut self) {
        let outcome = self.outcome.take().unwrap_or_else(|| Err(internal()));
        let state = self.app.state::<AppState>();
        let done = match outcome {
            Ok(report) => {
                // 取り込んだフォルダを覚える(画面で別のフォルダに変わっていても、取り込んだ先を覚える)
                remember_folder(&state, &self.folder);
                let mut s = state.import.lock();
                s.last_report = Some(report);
                s.error = None;
                DonePayload { ok: true, error: None }
            }
            Err(notice) => {
                let shown = text(&self.app, &notice);
                state.import.lock().error = Some(notice);
                DonePayload { ok: false, error: Some(shown) }
            }
        };
        state.import.lock().running = None;
        // ゲートを離してから、取り込みの終わりに 1 回数える(数えの失敗は注意に残す)
        drop(self.job.take());
        if let Err(notice) = request_count(&self.app) {
            remember_error(&self.app, notice);
        }
        let _ = self.app.emit("import-done", done);
    }
}

/// 取り込みの本体(別スレッドで動く)。終わり方は ImportEnd の Drop で後始末する。
fn run_import(app: AppHandle, folder: PathBuf, job: JobGuard) {
    let mut end = ImportEnd { app: app.clone(), folder: folder.clone(), outcome: None, job: Some(job) };
    end.outcome = Some(run_job(|| import_blocking(&app, &folder)));
}

/// 取り込みに成功したフォルダを設定に覚える(次の起動で戻す)。保存できなくても取り込みは成功のまま。
fn remember_folder(state: &AppState, folder: &Path) {
    let mut settings = state.settings.lock().unwrap_or_else(|e| e.into_inner());
    settings.last_import_dir = Some(folder.to_string_lossy().into_owned());
    if let Err(e) = settings.save(&state.settings_path) {
        eprintln!("設定を保存できませんでした: {e:#}");
    }
}

/// ingest を呼ぶ。進み具合は状態(running)に入れ、間隔を空けて import-progress を送る。
fn import_blocking(app: &AppHandle, folder: &Path) -> Result<Report> {
    let state = app.state::<AppState>();
    let con = db::connect(&state.data_dir.join(DB_FILE))?;
    let paths = Paths {
        data_dir: state.data_dir.clone(),
        models_dir: state.import.models_dir.clone(),
        ort_lib: state.import.ort_lib.clone(),
        master_dir: state.master_dir.clone(),
    };
    let mut readers = Readers::ocr(&paths.models_dir, &paths.ort_lib);
    let mut throttle = Throttle::default();
    let lang = state.settings.lock().unwrap_or_else(|e| e.into_inner()).lang.unwrap_or_else(i18n::default_lang);
    let on_progress = |p: Progress| {
        let info = RunningInfo::from_progress(&p);
        let last_of_all = info.total > 0 && info.done >= info.total;
        if throttle.due(Instant::now(), last_of_all) {
            let event = ProgressEvent {
                scanning: info.phase == Phase::Scanning,
                done: info.done,
                total: info.total,
                kind: info.kind.map(|k| kind_label(Tr(lang), k)),
                stage: info.stage.clone(),
            };
            let _ = app.emit("import-progress", event);
        }
        state.import.lock().running = Some(info);
    };
    ingest::ingest(&paths, &con, Some(folder), &mut readers, on_progress, &state.import.cancel)
}

/// ペースノートの取り込みの終わり(成功も、止めた・失敗したときも)。
#[derive(Serialize, Clone)]
struct PacenoteDone {
    ok: bool,
    error: Option<String>,
    /// 取り込んだコースの数(失敗したときは 0)
    courses: usize,
}

/// ペースノートの進み具合(コースの数)。
#[derive(Serialize, Clone, Copy)]
struct PacenoteProgress {
    done: usize,
    total: usize,
}

/// ペースノートの取り込みの元。
enum PacenoteSource {
    Web { resume: bool },
    Folder(PathBuf),
}

/// ペースノートの取り込みの後始末(RAII)。取り込みと同じく、どう終わっても状態を直し、ゲートを離し、
/// pacenotes-done を送る。失敗の理由はペースノートの欄(pacenote_error)に入れる(スクショの取り込みの欄とは分ける)。
struct PacenoteEnd {
    app: AppHandle,
    outcome: Option<Result<usize, Notice>>,
    job: Option<JobGuard>,
}

impl Drop for PacenoteEnd {
    fn drop(&mut self) {
        let outcome = self.outcome.take().unwrap_or_else(|| Err(internal()));
        let state = self.app.state::<AppState>();
        state.import.lock().pacenote_running = None;
        let done = match outcome {
            Ok(courses) => PacenoteDone { ok: true, error: None, courses },
            Err(notice) => {
                let shown = text(&self.app, &notice);
                state.import.lock().pacenote_error = Some(notice);
                PacenoteDone { ok: false, error: Some(shown), courses: 0 }
            }
        };
        drop(self.job.take());
        let _ = self.app.emit("pacenotes-done", done);
    }
}

/// ペースノートの取り込みを始める権利を取る。数えているものは止めて譲ってもらう。
/// 別の取り込み・ペースノートが動いていれば Err(BUSY_MESSAGE)。取れたら、前の失敗の理由を消して進み具合を 0 にする。
fn claim_pacenotes(app: &AppHandle) -> Result<JobGuard, Notice> {
    let state = app.state::<AppState>();
    let job = state.import.gate.start_preempting_counts(JobKind::Pacenotes, PREEMPT_WAIT).ok_or_else(busy)?;
    state.import.pacenote_cancel.store(false, Ordering::SeqCst);
    {
        let mut s = state.import.lock();
        s.pacenote_error = None;
        s.pacenote_running = Some(PacenoteRunning::default());
    }
    Ok(job)
}

/// koenvh.nl からペースノートを取る。resume なら、取ってあるページは取らずに続きから。
#[tauri::command]
pub async fn import_pacenotes_web(app: AppHandle, resume: bool) -> Result<(), String> {
    blocking(move || {
        let job = claim_pacenotes(&app).map_err(|n| text(&app, &n))?;
        std::thread::spawn(move || run_pacenotes(app, job, PacenoteSource::Web { resume }));
        Ok(())
    })
    .await
}

/// ダウンロード済みのフォルダ(選んだもの)からペースノートを読む。フォルダは殻のダイアログで選ぶ。
#[tauri::command]
pub fn import_pacenotes_folder(app: AppHandle) -> Result<(), String> {
    ensure_not_importing(&app).map_err(|n| text(&app, &n))?;
    let handle = app.clone();
    app.dialog().file().pick_folder(move |picked| {
        let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
            return;
        };
        std::thread::spawn(move || match claim_pacenotes(&handle) {
            Ok(job) => run_pacenotes(handle, job, PacenoteSource::Folder(path)),
            Err(notice) => {
                handle.state::<AppState>().import.lock().pacenote_error = Some(notice);
                reload_page(&handle);
            }
        });
    });
    Ok(())
}

/// ペースノートを止める。今のコースが終わったところで止まる(それまでの分は残る)。
#[tauri::command]
pub fn cancel_pacenotes(app: AppHandle) {
    app.state::<AppState>().import.pacenote_cancel.store(true, Ordering::SeqCst);
}

/// ペースノートの取り込み本体(別スレッドで動く)。終わり方は PacenoteEnd の Drop で後始末する。
fn run_pacenotes(app: AppHandle, job: JobGuard, source: PacenoteSource) {
    let mut end = PacenoteEnd { app: app.clone(), outcome: None, job: Some(job) };
    end.outcome = Some(run_job(|| pacenotes_blocking(&app, source)));
}

/// ペースノートの取り込みを呼ぶ。進み具合は状態と、間隔を空けた pacenotes-progress で送る。
fn pacenotes_blocking(app: &AppHandle, source: PacenoteSource) -> Result<usize> {
    let state = app.state::<AppState>();
    let con = db::connect(&state.data_dir.join(DB_FILE))?;
    let job = PacenoteJob {
        con: &con,
        data_dir: &state.data_dir,
        master_dir: &state.master_dir,
        cancel: state.import.pacenote_cancel.as_ref(),
    };
    let mut throttle = Throttle::default();
    let mut progress = |done: usize, total: usize| {
        state.import.lock().pacenote_running = Some(PacenoteRunning { done, total });
        if throttle.due(Instant::now(), done >= total) {
            let _ = app.emit("pacenotes-progress", PacenoteProgress { done, total });
        }
    };
    match source {
        PacenoteSource::Web { resume } => {
            let mut fetcher = WebFetcher::new();
            job.web(&mut fetcher, &mut std::thread::sleep, resume, &mut progress)
        }
        PacenoteSource::Folder(folder) => job.folder(&folder, &mut progress),
    }
}
