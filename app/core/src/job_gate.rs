//! 仕事を 1 つずつにする合図(JobGate)。スクショの取り込み・ペースノートの取り込み・取り込みの前の数え直しが
//! 同時に動かないようにする。殻(Tauri)は、仕事の前に try_start / request_recount を呼び、後始末は Drop に任せる。
//! - JobGuard は Drop で必ず離す。仕事が panic しても、guard の外へ抜けるときに離れる(run_job は panic を Err にする)。
//! - 数え直しは同時に 1 つ。動いている間に頼まれたら、終わったあと 1 回だけやり直す。取り込みの最中は飛ばす
//!   (取り込みは終わりに数え直すため)。止める合図(cancel_counts)が立つと、数えは次の画像で止まり、やり直しもしない。
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;

use crate::notice::Notice;

/// 別の仕事が動いているときの注意(殻がそのまま画面に出す。表示の言語で文にする)。
pub fn busy() -> Notice {
    Notice::new("job-busy", &[])
}

/// 仕事が panic したときの注意(中身は画面に出さない)。
pub fn internal() -> Notice {
    Notice::new("job-internal", &[])
}

/// 数え直しの待ちを見る間隔。
const POLL: Duration = Duration::from_millis(10);

/// 仕事の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    /// スクリーンショットの取り込み
    Import,
    /// ペースノートの取り込み
    Pacenotes,
    /// 新しい画像の数え直し(取り込みの前の確かめ)
    Count,
}

/// 数え直しを頼んだときの扱い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecountOutcome {
    /// 数えた(途中で頼まれた分は、続けてもう一度数えた)
    Counted,
    /// ほかの数え直しが動いている。終わったあと 1 回やり直すので、呼び出し側は何もしない
    Queued,
    /// 取り込み・ペースノートが動いている。取り込みの終わりに数える
    Skipped,
}

#[derive(Default)]
struct State {
    /// 今動いている仕事
    kind: Option<JobKind>,
    /// 数えている最中に、もう一度数えることを頼まれた
    recount_again: bool,
    /// 数えている最中の、止める合図
    count_cancel: Option<Arc<AtomicBool>>,
    /// 取り込みを始めようとして、数えが終わるのを待っている(待っている間は数え直しを続けない)
    waiting: bool,
}

/// 仕事を 1 つずつにする合図。Clone すると同じ合図を共有する。
#[derive(Clone, Default)]
pub struct JobGate {
    state: Arc<Mutex<State>>,
}

/// 仕事を取った印。Drop で合図を離す(途中で panic しても、guard が抜けるときに離れる)。
pub struct JobGuard {
    gate: JobGate,
    /// もう離したかどうか(離したあとの Drop では何もしない)
    released: bool,
}

/// 数え直しのために取った合図(数えるあいだ持つ)。
enum Begin {
    Counting(JobGuard),
    Queued,
    Skipped,
}

impl JobGate {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 今動いている仕事(何も動いていなければ None)。
    pub fn current(&self) -> Option<JobKind> {
        self.lock().kind
    }

    /// 仕事を始める。ほかの仕事が動いていれば None(待たない)。
    pub fn try_start(&self, kind: JobKind) -> Option<JobGuard> {
        let mut st = self.lock();
        if st.kind.is_some() {
            return None;
        }
        st.kind = Some(kind);
        Some(JobGuard { gate: self.clone(), released: false })
    }

    /// 取り込み・ペースノートを始める。数えているものがあれば止める合図を出し、終わるのを wait まで待つ。
    /// 取れたら Some。ほかの仕事(取り込み・ペースノート)が動いていれば、待たずに None。
    pub fn start_preempting_counts(&self, kind: JobKind, wait: Duration) -> Option<JobGuard> {
        {
            let mut st = self.lock();
            st.waiting = true;
            st.recount_again = false;
            if let Some(cancel) = &st.count_cancel {
                cancel.store(true, Ordering::SeqCst);
            }
        }
        let deadline = Instant::now() + wait;
        let got = loop {
            if let Some(job) = self.try_start(kind) {
                break Some(job);
            }
            if self.current() != Some(JobKind::Count) || Instant::now() >= deadline {
                break None;
            }
            thread::sleep(POLL);
        };
        self.lock().waiting = false;
        got
    }

    /// 数えている最中なら止める合図を出す。数えは次の画像で止まり(DB は変えない)、終わったあと数え直しもしない。
    pub fn cancel_counts(&self) {
        let mut st = self.lock();
        st.recount_again = false;
        if let Some(cancel) = &st.count_cancel {
            cancel.store(true, Ordering::SeqCst);
        }
    }

    fn begin_count(&self) -> Begin {
        let mut st = self.lock();
        // 取り込みを始めようと待っている仕事があるときは、数えて譲らない(取り込みの終わりに数える)
        if st.waiting {
            return Begin::Skipped;
        }
        match st.kind {
            None => {
                st.kind = Some(JobKind::Count);
                Begin::Counting(JobGuard { gate: self.clone(), released: false })
            }
            Some(JobKind::Count) => {
                st.recount_again = true;
                Begin::Queued
            }
            Some(_) => Begin::Skipped,
        }
    }
}

impl JobGuard {
    /// 数えの 1 回が終わったとき。頼まれていれば合図を持ったまま true(もう一度数える)。
    /// 頼まれていなければ合図を離して false。判断と離すことは同じ鍵の中でするので、頼みを取りこぼさない。
    fn next_round(&mut self) -> bool {
        let mut st = self.gate.lock();
        if st.recount_again && !st.waiting {
            st.recount_again = false;
            return true;
        }
        st.kind = None;
        st.recount_again = false;
        self.released = true;
        false
    }
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        if self.released {
            return;
        }
        let mut st = self.gate.lock();
        st.kind = None;
        st.recount_again = false;
    }
}

/// 数え直しを頼む。動いていなければ count を 1 回走らせる(止める合図は count に渡す)。
/// 数えている最中なら頼みを残し、終わったあと 1 回だけやり直す。取り込み・ペースノートの最中は走らせない。
/// count がエラーか panic をしたら、そこで止めて合図を離し、そのエラーを返す。
pub fn request_recount(gate: &JobGate, mut count: impl FnMut(&AtomicBool) -> Result<()>) -> Result<RecountOutcome, Notice> {
    let mut job = match gate.begin_count() {
        Begin::Counting(job) => job,
        Begin::Queued => return Ok(RecountOutcome::Queued),
        Begin::Skipped => return Ok(RecountOutcome::Skipped),
    };
    loop {
        let cancel = Arc::new(AtomicBool::new(false));
        gate.lock().count_cancel = Some(Arc::clone(&cancel));
        let round = run_job(|| count(&cancel));
        gate.lock().count_cancel = None;
        round?;
        if !job.next_round() {
            return Ok(RecountOutcome::Counted);
        }
    }
}

/// 仕事の本体を実行する。エラーは注意にし、panic は internal() にする(どちらでも呼び出し側は続けられる)。
pub fn run_job<T>(work: impl FnOnce() -> Result<T>) -> Result<T, Notice> {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => Err(Notice::of(&e)),
        Err(_) => Err(internal()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn nothing(_: &AtomicBool) -> Result<()> {
        Ok(())
    }

    #[test]
    fn one_job_at_a_time_and_the_gate_opens_when_the_guard_drops() {
        let gate = JobGate::default();
        let import = gate.try_start(JobKind::Import).expect("最初の仕事は取れる");
        assert_eq!(gate.current(), Some(JobKind::Import));
        assert!(gate.try_start(JobKind::Pacenotes).is_none(), "取り込み中はペースノートを始めない");
        assert!(gate.try_start(JobKind::Import).is_none(), "取り込み中は取り込みも始めない");
        drop(import);
        assert_eq!(gate.current(), None);
        assert!(gate.try_start(JobKind::Pacenotes).is_some(), "離したあとは次の仕事が取れる");
    }

    #[test]
    fn the_busy_message_is_the_one_the_page_shows() {
        assert_eq!(busy().text(crate::i18n::Tr(crate::settings::Lang::Ja)), "別の取り込み中です。終わってから押してください");
        assert_eq!(busy().text(crate::i18n::Tr(crate::settings::Lang::En)), "Another import is running. Try again when it finishes.");
    }

    #[test]
    fn a_panicking_job_still_releases_the_gate() {
        let gate = JobGate::default();
        // 仕事の closure が panic しても、guard の外へ抜けるときに離れる
        let g = gate.clone();
        let unwound = catch_unwind(AssertUnwindSafe(move || {
            let _job = g.try_start(JobKind::Import).unwrap();
            panic!("仕事が落ちた");
        }));
        assert!(unwound.is_err());
        assert_eq!(gate.current(), None, "panic のあとも合図は離れている");

        // run_job は panic を内部のエラーの文にする。そのあとも次の仕事は取れる
        let job = gate.try_start(JobKind::Import).unwrap();
        let result: Result<(), Notice> = run_job(|| panic!("boom"));
        assert_eq!(result, Err(internal()));
        drop(job);
        assert!(gate.try_start(JobKind::Pacenotes).is_some());
    }

    #[test]
    fn a_panicking_count_releases_the_gate_and_reports_the_internal_error() {
        let gate = JobGate::default();
        let result = request_recount(&gate, |_| panic!("数えで落ちた"));
        assert_eq!(result, Err(internal()));
        assert_eq!(gate.current(), None);
        assert_eq!(request_recount(&gate, nothing), Ok(RecountOutcome::Counted));
    }

    #[test]
    fn a_failed_count_stops_and_releases_the_gate() {
        let gate = JobGate::default();
        let result = request_recount(&gate, |_| Err(anyhow::anyhow!("OCR を準備できませんでした")));
        assert_eq!(result, Err(Notice::new("notice-raw", &[("error", "OCR を準備できませんでした")])));
        assert_eq!(gate.current(), None);
    }

    #[test]
    fn a_recount_while_an_import_runs_is_skipped_and_the_count_does_not_run() {
        let gate = JobGate::default();
        let _import = gate.try_start(JobKind::Import).unwrap();
        let ran = Cell::new(false);
        let outcome = request_recount(&gate, |_| {
            ran.set(true);
            Ok(())
        });
        assert_eq!(outcome, Ok(RecountOutcome::Skipped));
        assert!(!ran.get(), "取り込みの最中は数えない(終わりに数える)");
        assert_eq!(gate.current(), Some(JobKind::Import));
    }

    #[test]
    fn a_recount_requested_during_a_count_runs_exactly_one_more_time() {
        let gate = JobGate::default();
        let inner = gate.clone();
        let calls = Cell::new(0);
        let outcome = request_recount(&gate, |_| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                // 数えている最中の 2 回目の頼み(何回頼んでも、やり直しは 1 回)
                assert_eq!(request_recount(&inner, nothing), Ok(RecountOutcome::Queued));
                assert_eq!(request_recount(&inner, nothing), Ok(RecountOutcome::Queued));
            }
            Ok(())
        });
        assert_eq!(outcome, Ok(RecountOutcome::Counted));
        assert_eq!(calls.get(), 2, "頼まれた分の 1 回だけ、もう一度数える");
        assert_eq!(gate.current(), None);
    }

    #[test]
    fn cancelling_a_count_stops_its_round_and_a_rerun_asked_after_it_still_runs_once() {
        // フォルダを変えた想定: 数えの途中で止める合図を出し、そのあとに新しいフォルダの数え直しを頼む
        let gate = JobGate::default();
        let inner = gate.clone();
        let calls = Cell::new(0);
        let seen_cancel = Cell::new(false);
        let outcome = request_recount(&gate, |cancel| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                inner.cancel_counts();
                seen_cancel.set(cancel.load(Ordering::SeqCst));
                assert_eq!(request_recount(&inner, nothing), Ok(RecountOutcome::Queued));
            }
            Ok(())
        });
        assert_eq!(outcome, Ok(RecountOutcome::Counted));
        assert!(seen_cancel.get(), "止める合図は、いま数えている回の合図に届く");
        assert_eq!(calls.get(), 2, "止めたあとに頼まれた数え直しは、もう 1 回だけ走る");
        assert_eq!(gate.current(), None);
    }

    #[test]
    fn cancel_counts_drops_a_rerun_that_was_queued_before_it() {
        let gate = JobGate::default();
        let inner = gate.clone();
        let calls = Cell::new(0);
        let outcome = request_recount(&gate, |_| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                assert_eq!(request_recount(&inner, nothing), Ok(RecountOutcome::Queued));
                inner.cancel_counts();
            }
            Ok(())
        });
        assert_eq!(outcome, Ok(RecountOutcome::Counted));
        assert_eq!(calls.get(), 1, "止める合図のあとは、先に頼まれていた分も数えない");
    }

    #[test]
    fn each_round_gets_a_fresh_cancel_flag() {
        let gate = JobGate::default();
        let inner = gate.clone();
        let calls = Cell::new(0);
        let cancelled_in_round_two = Cell::new(true);
        let outcome = request_recount(&gate, |cancel| {
            calls.set(calls.get() + 1);
            match calls.get() {
                1 => {
                    inner.cancel_counts();
                    assert_eq!(request_recount(&inner, nothing), Ok(RecountOutcome::Queued));
                }
                _ => cancelled_in_round_two.set(cancel.load(Ordering::SeqCst)),
            }
            Ok(())
        });
        assert_eq!(outcome, Ok(RecountOutcome::Counted));
        assert_eq!(calls.get(), 2);
        assert!(!cancelled_in_round_two.get(), "次の回の合図は新しく、止まっていない");
    }

    #[test]
    fn a_count_asked_while_an_import_waits_for_the_gate_is_skipped() {
        let gate = JobGate::default();
        // 数えている最中(ここでは合図を直接持つ)に、取り込みが始めようと待つ
        let counting = gate.try_start(JobKind::Count).unwrap();
        let waiter = {
            let g = gate.clone();
            thread::spawn(move || g.start_preempting_counts(JobKind::Import, Duration::from_secs(5)))
        };
        // 待ち手が待ちに入るまで少し待つ
        thread::sleep(Duration::from_millis(200));
        let ran = Cell::new(false);
        let outcome = request_recount(&gate, |_| {
            ran.set(true);
            Ok(())
        });
        assert_eq!(outcome, Ok(RecountOutcome::Skipped), "待ち手がいるあいだは数えない");
        assert!(!ran.get());
        drop(counting);
        let got = waiter.join().unwrap();
        assert!(got.is_some(), "数えが離したら、取り込みが取る");
    }

    #[test]
    fn a_preempting_start_takes_a_free_gate_and_refuses_when_an_import_is_busy() {
        let gate = JobGate::default();
        let import = gate.start_preempting_counts(JobKind::Import, Duration::ZERO);
        assert!(import.is_some(), "空いていれば取れる");
        assert!(gate.start_preempting_counts(JobKind::Pacenotes, Duration::from_millis(50)).is_none());
        drop(import);
        assert_eq!(gate.current(), None);
    }

    #[test]
    fn a_preempting_start_during_a_count_cancels_it_and_gives_up_when_the_wait_is_over() {
        let gate = JobGate::default();
        let inner = gate.clone();
        let outcome = request_recount(&gate, |cancel| {
            // 数えの途中で取り込みを始めようとする(数えが終わるまで待てないので、待ち時間 0 で諦める)
            assert!(inner.start_preempting_counts(JobKind::Import, Duration::ZERO).is_none());
            assert!(cancel.load(Ordering::SeqCst), "取り込みを始めると数えは止まる");
            Ok(())
        });
        assert_eq!(outcome, Ok(RecountOutcome::Counted));
        assert_eq!(gate.current(), None);
    }
}
