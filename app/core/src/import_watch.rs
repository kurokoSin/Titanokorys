//! 取り込み元のフォルダの見張り(設計書 3.「自動検知」)。
//! フォルダの中の変更は notify で受け、連続した変更は DEBOUNCE(1 秒)待ってからまとめて 1 回数える。
//! フォルダが無いあいだは MISSING_POLL(3 秒)おきに存在を確かめ、現れたら見張りを始めて数える。
//! 見張りは 1 つだけ(フォルダを変えるときは作り直す)。数えるのは呼び出し側の on_tick(殻の recount)で、
//! ここは「いつ呼ぶか」だけを持つ。見張りには世代(Generation)の番号があり、新しい見張りを始めたり止めたりすると
//! 世代が進む。古い世代の見張りの通知は on_tick に渡さない(付け替えたあとに古い見張りが数え直す・画面を描き直すのを防ぐ)。
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// 変更の後、この間に次の変更が無ければ数える(連続した変更をまとめる)。
pub const DEBOUNCE: Duration = Duration::from_secs(1);
/// フォルダが無いときに存在を確かめる間隔。
pub const MISSING_POLL: Duration = Duration::from_secs(3);
/// 通知を待つ単位(止めた合図に気づく細かさ)。
const TICK: Duration = Duration::from_millis(200);

/// 見張りの世代。見張りを始める・止めるたびに進め、古い見張りの通知を捨てる。Clone すると同じ世代を共有する。
#[derive(Debug, Clone, Default)]
pub struct Generation(Arc<AtomicU64>);

impl Generation {
    /// 世代を 1 つ進め、新しい世代の番号を返す。
    pub fn advance(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// 番号 id が今の世代か(まだ有効な見張りか)。
    pub fn is_current(&self, id: u64) -> bool {
        self.0.load(Ordering::SeqCst) == id
    }
}

/// 通知を on_tick に渡す番。自分の世代が今のときだけ渡す。
struct Ticker<F: FnMut()> {
    generation: Generation,
    id: u64,
    on_tick: F,
}

impl<F: FnMut()> Ticker<F> {
    fn fire(&mut self) {
        if self.generation.is_current(self.id) {
            (self.on_tick)();
        }
    }
}

/// 連続した変更をまとめる。最後の変更から DEBOUNCE 経ったら 1 回だけ数え直す。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Debounce {
    last_change: Option<Instant>,
}

impl Debounce {
    /// 変更の通知が来た(待ちは最後の変更の時刻から数え直す)。
    pub fn note_change(&mut self, now: Instant) {
        self.last_change = Some(now);
    }

    /// 数え直す時刻になったら true を返し、待ちを空にする。
    pub fn take_due(&mut self, now: Instant) -> bool {
        match self.last_change {
            Some(last) if now.saturating_duration_since(last) >= DEBOUNCE => {
                self.last_change = None;
                true
            }
            _ => false,
        }
    }
}

/// 見張りの通知を、判断に要る形に分けたもの。
enum Note {
    /// 中身が変わった(または判断できない通知)
    Changed,
    /// 見張っているフォルダ自体が消えた
    Gone,
}

/// フォルダを見張る。Drop で止める(次の確かめのあとで止まり、Drop では待たない)。
pub struct FolderWatch {
    folder: PathBuf,
    stop: Arc<AtomicBool>,
}

impl FolderWatch {
    /// folder の見張りを始める。見張りが始まったとき(フォルダが現れたとき含む)・変更の 1 秒後・
    /// フォルダが消えたときに on_tick を別スレッドで呼ぶ。始めた時点で generation を進め、
    /// その世代の間だけ on_tick を呼ぶ(次に始めた見張りや止めた見張りの通知は届かない)。
    pub fn start(folder: PathBuf, generation: Generation, on_tick: impl FnMut() + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_folder = folder.clone();
        let thread_stop = Arc::clone(&stop);
        let id = generation.advance();
        let ticker = Ticker { generation, id, on_tick };
        thread::spawn(move || run(thread_folder, thread_stop, ticker));
        FolderWatch { folder, stop }
    }

    /// 見張っているフォルダ。フォルダを変えたかどうかの判断に使う。
    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// 見張りの本体。フォルダが無いあいだは MISSING_POLL おきに確かめ、あれば notify で見張る。
fn run<F: FnMut()>(folder: PathBuf, stop: Arc<AtomicBool>, mut ticker: Ticker<F>) {
    let (tx, rx) = mpsc::channel::<Note>();
    let mut watcher: Option<RecommendedWatcher> = None;
    let mut debounce = Debounce::default();
    let mut next_check = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        if watcher.is_none() && Instant::now() >= next_check {
            next_check = Instant::now() + MISSING_POLL;
            if let Ok(w) = attach(&folder, tx.clone()) {
                watcher = Some(w);
                ticker.fire();
            }
        }
        match rx.recv_timeout(TICK) {
            Ok(Note::Changed) => debounce.note_change(Instant::now()),
            Ok(Note::Gone) => {
                watcher = None;
                debounce = Debounce::default();
                next_check = Instant::now() + MISSING_POLL;
                ticker.fire();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if debounce.take_due(Instant::now()) {
            // 消えたフォルダに届いた変更は、見張りを外して存在の確かめに戻す
            if !folder.is_dir() {
                watcher = None;
                next_check = Instant::now() + MISSING_POLL;
            }
            ticker.fire();
        }
    }
}

/// folder を再帰的に見張り始める。フォルダが無ければ Err。
fn attach(folder: &Path, tx: mpsc::Sender<Note>) -> notify::Result<RecommendedWatcher> {
    if !folder.is_dir() {
        return Err(notify::Error::generic("フォルダがありません"));
    }
    let root = folder.to_path_buf();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        let note = match res {
            // 読むだけの通知では数え直さない
            Ok(event) if event.kind.is_access() => return,
            Ok(event) if matches!(event.kind, EventKind::Remove(_)) && event.paths.contains(&root) => Note::Gone,
            _ => Note::Changed,
        };
        let _ = tx.send(note);
    })?;
    watcher.watch(folder, RecursiveMode::Recursive)?;
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::import_state::{count_new, Counts};
    use std::fs;
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use std::sync::mpsc::{channel, Receiver};
    use std::sync::Arc;

    fn after(base: Instant, ms: u64) -> Instant {
        base + Duration::from_millis(ms)
    }

    #[test]
    fn a_change_is_due_only_after_one_quiet_second_and_then_cleared() {
        let base = Instant::now();
        let mut d = Debounce::default();
        assert!(!d.take_due(base), "変更が無ければ何も無い");
        d.note_change(base);
        assert!(!d.take_due(after(base, 999)));
        assert!(d.take_due(after(base, 1000)));
        assert!(!d.take_due(after(base, 2000)), "数えたら待ちは空になる");
    }

    #[test]
    fn a_burst_of_changes_waits_from_the_last_one() {
        let base = Instant::now();
        let mut d = Debounce::default();
        d.note_change(base);
        d.note_change(after(base, 400));
        d.note_change(after(base, 800));
        assert!(!d.take_due(after(base, 1500)), "最後の変更(800ms)から 1 秒経っていない");
        assert!(d.take_due(after(base, 1800)), "最後の変更から 1 秒経ったら 1 回だけ");
        assert!(!d.take_due(after(base, 1900)));
    }

    #[test]
    fn an_image_added_after_a_debounced_change_shows_up_in_the_next_count() {
        let t = tempfile::tempdir().unwrap();
        let (root, data) = (t.path().join("pictures"), t.path().join("data"));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.png"), b"A").unwrap();
        let con = db::connect(&data.join("wrc.db")).unwrap();
        // 偽の見出し判定: どの画像も WRC の画面とみなす(OCR を呼ばない)
        let before = count_new(&root, &data, &con, |_| Some(true), &AtomicBool::new(false)).unwrap().unwrap();
        assert_eq!(before, Counts { new_wrc: 1, known: 0, other: 0 });

        fs::write(root.join("b.png"), b"B").unwrap();
        let mut d = Debounce::default();
        let now = Instant::now();
        d.note_change(now);
        assert!(d.take_due(after(now, 1000)), "1 秒待ってから数え直す");
        let after_change = count_new(&root, &data, &con, |_| Some(true), &AtomicBool::new(false)).unwrap().unwrap();
        assert_eq!(after_change, Counts { new_wrc: 2, known: 0, other: 0 });
    }

    fn ticks() -> (Receiver<()>, impl FnMut() + Send + 'static) {
        let (tx, rx) = channel();
        (rx, move || {
            let _ = tx.send(());
        })
    }

    #[test]
    fn a_burst_of_new_files_in_the_watched_folder_ticks_once_after_the_debounce() {
        let t = tempfile::tempdir().unwrap();
        let folder = t.path().join("usb");
        fs::create_dir_all(&folder).unwrap();
        let (rx, on_tick) = ticks();
        let watch = FolderWatch::start(folder.clone(), Generation::default(), on_tick);
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok(), "見張りを始めたら 1 回数える");

        for n in 0..3 {
            fs::write(folder.join(format!("{n}.png")), b"x").unwrap();
        }
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok(), "変更の後に数える");
        assert!(rx.recv_timeout(Duration::from_millis(2500)).is_err(), "連続した変更は 1 回にまとめる");
        assert_eq!(watch.folder(), folder.as_path());
    }

    #[test]
    fn a_replaced_generation_is_not_ticked_any_more() {
        let t = tempfile::tempdir().unwrap();
        let folder = t.path().join("usb");
        fs::create_dir_all(&folder).unwrap();
        let (rx, on_tick) = ticks();
        let generation = Generation::default();
        let watch = FolderWatch::start(folder.clone(), generation.clone(), on_tick);
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok(), "見張りを始めたら 1 回数える");

        // 新しい見張りを始めた(または止めた)あとは、古い見張りの変更の通知は届かない
        generation.advance();
        fs::write(folder.join("late.png"), b"x").unwrap();
        assert!(
            rx.recv_timeout(Duration::from_millis(2500)).is_err(),
            "古い世代の見張りは数え直さない"
        );
        drop(watch);
    }

    #[test]
    fn the_ticker_passes_ticks_only_while_its_generation_is_current() {
        let generation = Generation::default();
        let id = generation.advance();
        let count = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&count);
        let mut ticker = Ticker { generation: generation.clone(), id, on_tick: move || {
            seen.fetch_add(1, Ordering::SeqCst);
        } };
        ticker.fire();
        assert_eq!(count.load(Ordering::SeqCst), 1);
        generation.advance();
        ticker.fire();
        assert_eq!(count.load(Ordering::SeqCst), 1, "世代が替わったあとの通知は捨てる");
    }

    #[test]
    fn a_missing_folder_is_checked_every_few_seconds_and_counted_when_it_appears() {
        let t = tempfile::tempdir().unwrap();
        let folder = t.path().join("usb");
        let (rx, on_tick) = ticks();
        let watch = FolderWatch::start(folder.clone(), Generation::default(), on_tick);
        assert!(rx.recv_timeout(Duration::from_millis(1000)).is_err(), "無いあいだは数えない");

        fs::create_dir_all(&folder).unwrap();
        assert!(
            rx.recv_timeout(MISSING_POLL + Duration::from_secs(2)).is_ok(),
            "{MISSING_POLL:?} おきの確かめで見つけたら数える"
        );
        drop(watch);
    }
}
