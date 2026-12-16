//! 取り込み画面に出す状態(設計書 3.)。新しい画像の数え方(count_new)、進み具合の表し方(RunningInfo)、
//! 注意の直し方の一言(hint_for)をまとめる。取り込みの中身は ingest.rs、画面の HTML は web/import.rs。
use std::path::Path;
use std::sync::atomic::AtomicBool;

use anyhow::Result;
use rusqlite::Connection;
use serde::Serialize;

use crate::images;
use crate::ingest::{Progress, Report};
use crate::notice::Notice;
use crate::screens::Kind;

/// 取り込み元の画像の数(WRC の画像の中での内訳)。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    /// 新しい WRC の画像(取り込むと入るもの)
    pub new_wrc: usize,
    /// アプリに中身の同じものが既にある画像(取り込み済み)
    pub known: usize,
    /// WRC の画面でない・読めなかった画像(対象外)
    pub other: usize,
}

/// 進み具合の段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Phase {
    /// 取り込み元の候補を調べている(見出しを読む)
    Scanning,
    /// アプリの画像を読んでいる
    Reading,
}

/// 取り込み中の進み具合(Progress を画面に出す形にしたもの)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunningInfo {
    pub phase: Phase,
    pub done: usize,
    pub total: usize,
    /// 読んでいる画像のファイル名(調べている段階では None)
    pub file: Option<String>,
    /// 読み終わった画像の種類(読んでいる段階だけ)
    pub kind: Option<Kind>,
    /// サービスエリア・結果画面のステージ名(分からなければ None)
    pub stage: Option<String>,
}

impl RunningInfo {
    pub fn from_progress(progress: &Progress) -> Self {
        match progress {
            Progress::Scanning { done, total } => {
                RunningInfo { phase: Phase::Scanning, done: *done, total: *total, file: None, kind: None, stage: None }
            }
            Progress::Reading { done, total, file, kind, stage } => RunningInfo {
                phase: Phase::Reading,
                done: *done,
                total: *total,
                file: Some(file.clone()),
                kind: Some(*kind),
                stage: stage.clone(),
            },
        }
    }
}

/// ペースノートの取り込み中の進み具合(コースの数)。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct PacenoteRunning {
    pub done: usize,
    pub total: usize,
}

/// 取り込み画面に出す状態。shell(Tauri の殻)が作って router::Ctx に渡す。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ImportStatus {
    /// 取り込み元のフォルダ(前回のフォルダ、または選んだフォルダ)
    pub folder: Option<String>,
    /// フォルダが今あるか(USB を抜いたときなどは無い)
    pub folder_exists: bool,
    /// フォルダの中に「EA SPORTS™ WRC」のフォルダがあるか(無ければ「WRC 用のフォルダを作る」を出す)
    pub has_wrc_folder: bool,
    /// 自動で新しい画像を探すか
    pub auto_detect: bool,
    /// 数えた結果。まだ数えていなければ None
    pub counts: Option<Counts>,
    /// 取り込み中なら進み具合
    pub running: Option<RunningInfo>,
    /// 前回の取り込みの結果
    pub last_report: Option<Report>,
    /// 直近の取り込み・数え直しで起きた問題(画面の上に出す。次に取り込みを始めると消す)
    pub error: Option<Notice>,
    /// ペースノートの取り込み中なら進み具合(動いていなければ None)。画面を開き直しても出す
    pub pacenote_running: Option<PacenoteRunning>,
    /// 直近のペースノートの取り込みの問題(ペースノートの欄に出す。スクショの取り込みの error とは分ける)
    pub pacenote_error: Option<Notice>,
}

/// 取り込み元の新しい WRC の画像を数える(images::scan をコピーせずに使う)。
/// WRC のフォルダがあればその中だけを見て、見出しは読まない。無ければ見出しを header_check で読む。
/// 中身の同じ画像がアプリに既にあれば「取り込み済み」、WRC でなかった画像は覚えて次から飛ばす。
/// cancel が立ったら None を返す(途中の結果は覚えない)。
pub fn count_new(
    folder: &Path,
    data_dir: &Path,
    con: &Connection,
    header_check: impl FnMut(&Path) -> Option<bool>,
    cancel: &AtomicBool,
) -> Result<Option<Counts>> {
    let scanned = images::scan(folder, data_dir, con, cancel, |_, _| {}, header_check)?;
    Ok(scanned.map(|s| Counts { new_wrc: s.new.len(), known: s.known, other: s.skipped }))
}

/// 直し方の一言の番号(翻訳ファイルのキー)。対象外の画像・読めなかった画像に付ける。
pub const HINT_NOT_WRC: &str = "hint-not-wrc";
const HINT_SPLITS: &str = "hint-splits";
const HINT_CAR: &str = "hint-car";
const HINT_TIME: &str = "hint-time";

/// 注意(ingest の Report.warnings など)に、直し方の一言を付ける(キーの番号で決める)。当てはまらなければ None。
pub fn hint_for(n: &Notice) -> Option<&'static str> {
    match n.key {
        // 表に無い車(車名が照合できない)・クラスが見つからない車
        "notice-car-spec" | "notice-class" => Some(HINT_CAR),
        "notice-time-file" => Some(HINT_TIME),
        "notice-read" | "notice-heading" | "notice-time" | "notice-run-row" => Some(HINT_NOT_WRC),
        _ => None,
    }
}

/// 走行の検証の文(DB の check。日本語の文のまま)に直し方の一言を付ける。
/// 「スプリット欠け」だけが直し方を持つ。
pub fn hint_for_check(check: &str) -> Option<&'static str> {
    check.contains("スプリット欠け").then_some(HINT_SPLITS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use std::cell::RefCell;
    use std::fs;
    use std::path::PathBuf;

    fn touch(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn open_db(dir: &Path) -> Connection {
        db::connect(&dir.join("wrc.db")).unwrap()
    }

    #[test]
    fn inside_wrc_folder_counts_every_new_image_without_reading_headers() {
        let t = tempfile::tempdir().unwrap();
        let (root, data) = (t.path().join("usb"), t.path().join("data"));
        touch(&root.join("EA SPORTS™ WRC/a.png"), b"A");
        touch(&root.join("EA SPORTS™ WRC/b.png"), b"B");
        touch(&root.join("loose.png"), b"L"); // WRC のフォルダの外は数えない
        let con = open_db(t.path());

        let counts = count_new(&root, &data, &con, |_| panic!("WRC のフォルダの中では見出しを読まない"), &AtomicBool::new(false))
            .unwrap()
            .unwrap();
        assert_eq!(counts, Counts { new_wrc: 2, known: 0, other: 0 });
    }

    #[test]
    fn without_wrc_folder_headers_decide_and_known_images_are_counted_after_copy() {
        let t = tempfile::tempdir().unwrap();
        let (root, data) = (t.path().join("pictures"), t.path().join("data"));
        touch(&root.join("a.png"), b"A"); // WRC の画面
        touch(&root.join("b.png"), b"B"); // WRC でない画面
        touch(&root.join("sub/c.jpg"), b"C"); // 読めない
        let con = open_db(t.path());
        let checks = RefCell::new(Vec::<String>::new());
        let header = |p: &Path| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            checks.borrow_mut().push(name.clone());
            match name.as_str() {
                "b.png" => Some(false),
                "c.jpg" => None,
                _ => Some(true),
            }
        };
        let first = count_new(&root, &data, &con, header, &AtomicBool::new(false)).unwrap().unwrap();
        assert_eq!(first, Counts { new_wrc: 1, known: 0, other: 2 });
        assert_eq!(*checks.borrow(), vec!["a.png", "b.png", "c.jpg"]);

        // a.png だけを取り込んだあとは、a.png が「取り込み済み」に入る。
        // b.png は覚えてあるので見出しを読まず、c.jpg は今回も読めないまま
        let copied = images::scan(&root, &data, &con, &AtomicBool::new(false), |_, _| {}, |p| {
            (p.file_name().unwrap() == "a.png").then_some(true)
        })
        .unwrap()
        .unwrap();
        assert_eq!(copied.new.len(), 1);
        images::copy_into(&copied.new, &data);
        let header_calls = RefCell::new(0);
        let second = count_new(&root, &data, &con, |p| {
            *header_calls.borrow_mut() += 1;
            (p.file_name().unwrap() != "c.jpg").then_some(true)
        }, &AtomicBool::new(false))
        .unwrap()
        .unwrap();
        assert_eq!(second, Counts { new_wrc: 0, known: 1, other: 2 });
        assert_eq!(*header_calls.borrow(), 1, "見出しを読むのは c.jpg だけ");
    }

    #[test]
    fn a_cancelled_count_returns_none_and_remembers_nothing() {
        let t = tempfile::tempdir().unwrap();
        let (root, data) = (t.path().join("pictures"), t.path().join("data"));
        touch(&root.join("a.png"), b"A");
        touch(&root.join("b.png"), b"B");
        let con = open_db(t.path());
        let got = count_new(&root, &data, &con, |_| Some(false), &AtomicBool::new(true)).unwrap();
        assert_eq!(got, None);
        let remembered: i64 = con.query_row("SELECT COUNT(*) FROM skipped_images", [], |r| r.get(0)).unwrap();
        assert_eq!(remembered, 0);
    }

    #[test]
    fn missing_folder_counts_zero() {
        let t = tempfile::tempdir().unwrap();
        let con = open_db(t.path());
        let gone: PathBuf = t.path().join("no-such-usb");
        let got = count_new(&gone, &t.path().join("data"), &con, |_| Some(true), &AtomicBool::new(false)).unwrap();
        assert_eq!(got, Some(Counts::default()));
    }

    #[test]
    fn hints_follow_the_notice_key() {
        assert_eq!(hint_for_check("Stage: スプリット欠け(4区間のみ)"), Some(HINT_SPLITS));
        assert_eq!(hint_for_check("OK"), None);
        let car = Notice::new("notice-car-spec", &[("name", "x.png"), ("car", "Foo")]);
        assert_eq!(hint_for(&car), Some(HINT_CAR));
        assert_eq!(hint_for(&Notice::new("notice-class", &[("car", "Toyota X")])), Some(HINT_CAR));
        assert_eq!(hint_for(&Notice::new("notice-time-file", &[("name", "a.png")])), Some(HINT_TIME));
        let read = Notice::new("notice-read", &[("name", "b.png"), ("error", "broken")]);
        assert_eq!(hint_for(&read), Some(HINT_NOT_WRC));
        assert_eq!(hint_for(&Notice::new("notice-heading", &[("name", "c.png"), ("error", "x")])), Some(HINT_NOT_WRC));
        assert_eq!(hint_for(&Notice::new("notice-time", &[("name", "d.png")])), Some(HINT_NOT_WRC));
        assert_eq!(hint_for(&Notice::new("notice-copy", &[("name", "e.png"), ("error", "full disk")])), None);
        assert_eq!(hint_for(&Notice::new("notice-time-future", &[("time", "2099-01-01 00:00:00")])), None);
    }

    #[test]
    fn running_info_follows_progress() {
        let scanning = RunningInfo::from_progress(&Progress::Scanning { done: 3, total: 40 });
        assert_eq!(
            scanning,
            RunningInfo { phase: Phase::Scanning, done: 3, total: 40, file: None, kind: None, stage: None }
        );
        let reading = RunningInfo::from_progress(&Progress::Reading {
            done: 7,
            total: 12,
            file: "EA SPORTS™ WRC_1.png".to_string(),
            kind: Kind::Standings,
            stage: Some("Vellavere".to_string()),
        });
        assert_eq!(reading.phase, Phase::Reading);
        assert_eq!((reading.done, reading.total), (7, 12));
        assert_eq!(reading.kind, Some(Kind::Standings));
        assert_eq!(reading.stage.as_deref(), Some("Vellavere"));
        assert_eq!(reading.file.as_deref(), Some("EA SPORTS™ WRC_1.png"));
    }
}
