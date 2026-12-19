//! 確認用のコマンド。取り込み画面(Tauri)ができるまで、取り込みを手で動かすときに使う。
//!
//! titanokorys-cli ingest --data <アプリのデータ> --models <OCR のモデル> --ort <ONNX Runtime> \
//!     [--from <取り込み元>] [--master <マスタの data フォルダ>]
//!
//! titanokorys-cli icons [--data <アプリのデータ>] <画像>…
//!     天気・路面のコンディションのアイコンの画素(16 進)と、今の見本での判定を 1 行ずつ出す。
//!     見本(src/weather_templates.in / src/condition_templates.in)を作るときに使う。
//!
//! キャッシュ(ocr_cache)が全部あれば OCR は動かない(モデルと ONNX Runtime は使われない)。
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use anyhow::{bail, Context, Result};
use titanokorys_core::db;
use titanokorys_core::i18n::Tr;
use titanokorys_core::settings::Lang;
use titanokorys_core::ingest::{ingest, Paths, Progress, Readers, Report};
use titanokorys_core::screens::Kind;

const USAGE: &str = "使い方: titanokorys-cli ingest --data <アプリのデータ> --models <OCR のモデル> \
--ort <ONNX Runtime> [--from <取り込み元>] [--master <マスタの data フォルダ>]\n\
       titanokorys-cli icons [--data <アプリのデータ>] <画像>…";

/// アイコンの画素と判定を出す(タブ区切り: 種類・判定・16 進・ファイル)。サービスエリアの天気と路面、
/// STAGES 画面のカードの天気と路面(カードは天気の丸の中心 x も)。見本(src/*_templates.in)を作るときに使う。
fn run_icons(files: &[String]) -> Result<()> {
    use titanokorys_core::icons;
    if files.is_empty() {
        bail!("{USAGE}");
    }
    // --data <アプリのデータ> があれば、その ocr_cache の OCR の結果を使う(STAGES 画面の路面の位置は文字から決める)
    let (data, files) = match files {
        [flag, dir, rest @ ..] if flag == "--data" => (Some(std::path::PathBuf::from(dir)), rest),
        _ => (None, files),
    };
    for f in files {
        let boxes = data
            .as_ref()
            .and_then(|d| {
                let sha = titanokorys_core::shot::sha1_file(std::path::Path::new(f)).ok()?;
                titanokorys_core::shot::load_cache(&d.join("ocr_cache").join(format!("{sha}.json")))
            })
            .and_then(titanokorys_core::shot::CacheEntry::into_data)
            .map(|c| (c.boxes, c.frame))
            .unwrap_or_default();
        let (boxes, frame) = boxes;
        let line = |what: &str, got: Option<&str>, px: &[[u8; 3]]| {
            println!("{what}\t{}\t{}\t{f}", got.unwrap_or("-"), icons::to_hex(px));
        };
        let read = icons::with_frame(std::path::Path::new(f), frame, |frame| {
            (icons::icon_pixels(frame), icons::condition_pixels(frame), icons::find_cards(frame, &boxes))
        })?;
        let Some((weather, condition, cards)) = read else {
            eprintln!("16:9 でない画像: {f}");
            continue;
        };
        line("service-weather", icons::weather(&weather), &weather);
        line("service-condition", icons::condition(&condition), &condition);
        for c in &cards {
            line(&format!("card-weather@{:.4}", c.x), icons::weather(&c.weather), &c.weather);
            line(&format!("card-condition@{:.4}", c.x), icons::condition(&c.condition), &c.condition);
        }
    }
    Ok(())
}

struct IngestArgs {
    data: PathBuf,
    models: PathBuf,
    ort: PathBuf,
    from: Option<PathBuf>,
    master: PathBuf,
}

/// 既定のマスタの場所(リポジトリの data/)。
fn default_master() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn parse_ingest(args: &[String]) -> Result<IngestArgs> {
    let (mut data, mut models, mut ort, mut from, mut master) = (None, None, None, None, None);
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let target = match flag.as_str() {
            "--data" => &mut data,
            "--models" => &mut models,
            "--ort" => &mut ort,
            "--from" => &mut from,
            "--master" => &mut master,
            other => bail!("知らない引数です: {other}\n{USAGE}"),
        };
        let value = rest.next().with_context(|| format!("{flag} の値がありません"))?;
        *target = Some(PathBuf::from(value));
    }
    Ok(IngestArgs {
        data: data.with_context(|| format!("--data が必要です\n{USAGE}"))?,
        models: models.with_context(|| format!("--models が必要です\n{USAGE}"))?,
        ort: ort.with_context(|| format!("--ort が必要です\n{USAGE}"))?,
        from,
        master: master.unwrap_or_else(default_master),
    })
}

/// 画面の種類の名前(報告に出す日本語)。
fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Vehicle => "車両選択",
        Kind::Service => "サービスエリア",
        Kind::Loading => "ローディング",
        Kind::Stages => "ステージ一覧",
        Kind::Standings => "結果(STANDINGS)",
        Kind::Splits => "結果(SPLITS)",
        Kind::ResultsOther => "結果",
        Kind::Other => "その他",
    }
}

fn print_progress(p: Progress) {
    match p {
        Progress::Scanning { done, total } => eprintln!("  取り込み元を調べています [{done}/{total}]"),
        Progress::Reading { done, total, file, kind, stage } => {
            let stage = stage.map(|s| format!("({s})")).unwrap_or_default();
            eprintln!("  [{done}/{total}] {}{stage} {file}", kind_label(kind));
        }
    }
}

fn print_report(r: &Report) {
    println!(
        "取り込み元: 新しくコピー {} 枚 / 既にあった {} 枚 / WRC でない・読めない {} 枚",
        r.copied, r.known, r.skipped_non_wrc
    );
    println!("画像: {} 枚(OCR で読んだ {} 枚 / WRC の大きさでない {} 枚)", r.images, r.ocr_read, r.unsupported_aspect);
    println!(
        "走行: 新しく {} 件 / 更新 {} 件 / 削除 {} 件 / メモがあるので残した {} 件",
        r.added_runs.len(),
        r.updated_runs,
        r.removed_runs,
        r.stale_runs
    );
    println!("自己ベスト更新: {} 件 / 諸元の値が変わった車: {} 台", r.pb_updates, r.cars_updated);
    for run in &r.added_runs {
        let retired = if run.retired { "  リタイア" } else { "" };
        println!("  + {}  {:<16} {:<22} {}{}", run.taken_at, run.stage, run.car, run.time, retired);
    }
    for w in &r.warnings {
        println!("注意: {}", w.text(Tr(Lang::Ja)));
    }
    for w in &r.time_warnings {
        println!("時刻の注意: {}", w.text(Tr(Lang::Ja)));
    }
}

fn run_ingest(args: &[String]) -> Result<()> {
    let a = parse_ingest(args)?;
    let paths = Paths {
        data_dir: a.data.clone(),
        models_dir: a.models.clone(),
        ort_lib: a.ort.clone(),
        master_dir: a.master,
    };
    let con = db::connect(&paths.data_dir.join("wrc.db"))?;
    let mut readers = Readers::ocr(&paths.models_dir, &paths.ort_lib);
    let cancel = AtomicBool::new(false);
    let report = ingest(&paths, &con, a.from.as_deref(), &mut readers, print_progress, &cancel)?;
    print_report(&report);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("ingest") => run_ingest(&args[1..]),
        Some("icons") => run_icons(&args[1..]),
        Some("--help" | "-h") => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(anyhow::anyhow!("{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("エラー: {e:#}");
            ExitCode::FAILURE
        }
    }
}
