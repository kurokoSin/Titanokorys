//! 取り込みの画面(/import、設計書 3.)。状態(ImportStatus)は殻から Ctx で受け取り、ここでは描くだけにする。
//! 操作(フォルダを選ぶ・取り込む・止める…)は殻のコマンド(invoke)で行い、この画面の JS が呼ぶ。
//! 前回の結果の走行には 1 走の詳細の URL を付け、スプリット欠けの注意は走行の検証の文から出す。
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::i18n::{int_arg, s as txt, Tr};
use crate::import_state::{hint_for, hint_for_check, ImportStatus, PacenoteRunning, RunningInfo, HINT_NOT_WRC};
use crate::runs::check_text;
use crate::ingest::Report;
use crate::router::{Ctx, Request};
use crate::screens::Kind;
use crate::web;

/// 注意 1 件(文と、直し方の一言)。
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    pub hint: Option<String>,
}

/// 新しく入った走行の 1 行。
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct RunRow {
    /// 1 走の詳細の id(DB に見つからなければ None)
    pub id: Option<i64>,
    pub stage: String,
    pub car: String,
    pub time: String,
    pub retired: bool,
    /// 同じステージ・車で一番速い(自己ベスト更新)
    pub pb: bool,
}

/// 前回の取り込みの結果の画面。
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ReportView {
    pub added: Vec<RunRow>,
    pub pb_updates: usize,
    pub images: usize,
    pub copied: usize,
    pub skipped: usize,
    pub notes: Vec<Note>,
}

/// 数えた結果の画面(新しい画像・取り込み済み・対象外)。
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CountsView {
    pub new_wrc: usize,
    pub known: usize,
    pub other: usize,
}

/// 取り込み中の進み具合の画面。active が偽なら「進み具合」の欄は隠す。
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct RunningView {
    pub active: bool,
    pub scanning: bool,
    pub done: usize,
    pub total: usize,
    /// 読み取り中の画面の名前(調べている段階では空)
    pub kind: String,
    /// サービスエリア・結果画面のステージ名(無ければ空)
    pub stage: String,
}

/// ペースノートの取り込みの状態(DB の pacenotes と stages から)。
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct PacenoteView {
    /// ペースノートのあるコースの数
    pub courses: i64,
    /// 取り込み対象のコースの数(コース一覧に載っているもの)
    pub total: i64,
    pub done: bool,
    pub partial: bool,
}

/// テンプレートの文脈。
#[derive(Serialize)]
struct Page {
    folder: Option<String>,
    folder_exists: bool,
    has_wrc_folder: bool,
    auto_detect: bool,
    counts: Option<CountsView>,
    running: RunningView,
    /// スクショの取り込み・ペースノートの取り込みのどちらかが動いている(始めるボタンを押せないようにする)
    busy: bool,
    report: Option<ReportView>,
    pacenotes: PacenoteView,
    pacenote_running: Option<PacenoteRunning>,
    pacenote_error: Option<String>,
    error: Option<String>,
}

/// 読み取った画面の種類の名前(表示の言語で)。進み具合の欄に出す。
pub fn kind_label(tr: Tr, kind: Kind) -> String {
    let key = match kind {
        Kind::Vehicle => "import-kind-vehicle",
        Kind::Service => "import-kind-service",
        Kind::Loading => "import-kind-loading",
        Kind::Stages => "import-kind-stages",
        Kind::Standings | Kind::Splits | Kind::ResultsOther => "import-kind-results",
        Kind::Other => "import-kind-other",
    };
    tr.t(key, &[])
}

/// 取り込みの画面を描く。
pub fn page(ctx: &Ctx, req: &Request) -> Result<String> {
    let default = ImportStatus::default();
    let status = ctx.import_status.unwrap_or(&default);
    let view = Page {
        folder: status.folder.clone(),
        folder_exists: status.folder_exists,
        has_wrc_folder: status.has_wrc_folder,
        auto_detect: status.auto_detect,
        counts: status.counts.map(|c| CountsView { new_wrc: c.new_wrc, known: c.known, other: c.other }),
        running: running_view(Tr(ctx.lang), status.running.as_ref()),
        busy: status.running.is_some() || status.pacenote_running.is_some(),
        report: status.last_report.as_ref().map(|r| report_view(Tr(ctx.lang), ctx.con, r)).transpose()?,
        pacenotes: pacenote_view(ctx.con)?,
        pacenote_running: status.pacenote_running,
        pacenote_error: status.pacenote_error.as_ref().map(|n| n.text(Tr(ctx.lang))),
        error: status.error.as_ref().map(|n| n.text(Tr(ctx.lang))),
    };
    web::render(ctx, req, "import.html", "import_page", &view)
}

fn running_view(tr: Tr, running: Option<&RunningInfo>) -> RunningView {
    match running {
        None => RunningView { active: false, scanning: false, done: 0, total: 0, kind: String::new(), stage: String::new() },
        Some(r) => RunningView {
            active: true,
            scanning: r.phase == crate::import_state::Phase::Scanning,
            done: r.done,
            total: r.total,
            kind: r.kind.map(|k| kind_label(tr, k)).unwrap_or_default(),
            stage: r.stage.clone().unwrap_or_default(),
        },
    }
}

/// 前回の結果を画面の形にする。新しい走行は id と検証の注意を DB から引く。
fn report_view(tr: Tr, con: &Connection, report: &Report) -> Result<ReportView> {
    let mut added = Vec::with_capacity(report.added_runs.len());
    let mut notes = Vec::new();
    for run in &report.added_runs {
        let found: Option<(i64, Option<String>)> = con
            .query_row("SELECT id, \"check\" FROM v_runs WHERE run_key = ?1", [&run.run_key], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let (id, check) = match found {
            Some((id, check)) => (Some(id), check.unwrap_or_default()),
            None => (None, String::new()),
        };
        // スプリットの欠けなど、直し方のある検証の注意は走行ごとに出す
        if let Some(hint) = hint_for_check(&check) {
            let text = tr.t(
                "import-check-note",
                &[("stage", txt(&run.stage)), ("car", txt(&run.car)), ("check", txt(check_text(tr, &check)))],
            );
            notes.push(Note { text, hint: Some(tr.t(hint, &[])) });
        }
        added.push(RunRow {
            id,
            stage: run.stage.clone(),
            car: run.car.clone(),
            time: run.time.clone(),
            retired: run.retired,
            pb: run.pb_update,
        });
    }
    if report.skipped_non_wrc > 0 {
        notes.push(Note {
            text: tr.t("notice-skipped-non-wrc", &[("n", int_arg(report.skipped_non_wrc as i64))]),
            hint: Some(tr.t(HINT_NOT_WRC, &[])),
        });
    }
    if report.unsupported_aspect > 0 {
        notes.push(Note {
            text: tr.t("notice-skipped-aspect", &[("n", int_arg(report.unsupported_aspect as i64))]),
            hint: Some(tr.t(HINT_NOT_WRC, &[])),
        });
    }
    for w in report.warnings.iter().chain(&report.time_warnings) {
        notes.push(Note { text: w.text(tr), hint: hint_for(w).map(|k| tr.t(k, &[])) });
    }
    Ok(ReportView {
        added,
        pb_updates: report.pb_updates,
        images: report.images,
        copied: report.copied,
        skipped: report.skipped_non_wrc,
        notes,
    })
}

/// ペースノートのあるコースの数と、コース一覧の数。全部そろえば done、途中なら partial。
fn pacenote_view(con: &Connection) -> Result<PacenoteView> {
    let courses: i64 = con.query_row("SELECT COUNT(DISTINCT stage_id) FROM pacenotes", [], |r| r.get(0))?;
    let total: i64 = con.query_row("SELECT COUNT(*) FROM stages WHERE in_master = 1", [], |r| r.get(0))?;
    Ok(PacenoteView { courses, total, done: total > 0 && courses >= total, partial: courses > 0 && courses < total })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_labels_are_the_screen_names() {
        let ja = Tr(crate::settings::Lang::Ja);
        assert_eq!(kind_label(ja, Kind::Standings), "結果画面");
        assert_eq!(kind_label(ja, Kind::Splits), "結果画面");
        assert_eq!(kind_label(ja, Kind::Service), "サービスエリア");
        assert_eq!(kind_label(ja, Kind::Vehicle), "車両選択");
        assert_eq!(kind_label(Tr(crate::settings::Lang::En), Kind::Standings), "Results");
    }
}
