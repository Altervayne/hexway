//! Quitting while Explorer does not answer. The shell's appbar calls wait on
//! Explorer with no limit, and so do COM and the shell's change reports as
//! they are let go, so a frozen Explorer would keep Hexway alive for as long
//! as it is frozen. From the moment a quit looks here, Explorer is pinged
//! under a bound, and each appbar call goes out on a thread of its own and
//! is waited for a bounded time. Once one of them went unanswered nothing
//! more is asked of Explorer: a bar whose window is gone is no appbar any
//! more, the guardian puts the Windows taskbar's auto-hide back from the
//! record, and the process ends without unwinding what would wait. Before a
//! quit nothing here changes a call.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
use windows::Win32::UI::WindowsAndMessaging::SMTO_NORMAL;

// -- Crate Imports --
use super::callback_guard::caught;
use super::shell_wait::answers_ping;
use super::taskbar::{CallEvent, TASKBAR_CALL_BOUND};
use super::tray::{ExplorerTray, trace_start};

/// How long a quit waits for Explorer to answer a ping.
pub(crate) const QUIT_PING_LIMIT: Duration = Duration::from_secs(1);

/// What this process's quit knows of Explorer.
pub(super) static QUIT: ExplorerAtQuit = ExplorerAtQuit::new();

/// Whether a quit is under way, and whether Explorer left it unanswered.
pub(super) struct ExplorerAtQuit {
    quitting: AtomicBool,
    silent: AtomicBool,
}

impl ExplorerAtQuit {
    const fn new() -> ExplorerAtQuit {
        ExplorerAtQuit { quitting: AtomicBool::new(false), silent: AtomicBool::new(false) }
    }

    /// Whether a quit found that Explorer does not answer: nothing more is
    /// asked of it.
    pub(super) fn silent(&self) -> bool {
        self.silent.load(Ordering::Relaxed)
    }

    /// A call to Explorer went unanswered for its whole bound. Counts only
    /// for a quit.
    pub(super) fn note_unanswered(&self) {
        if self.quitting.load(Ordering::Relaxed) && !self.silent.swap(true, Ordering::Relaxed) {
            eprintln!("hexway: Explorer does not answer, so the quit goes on without it");
            // A panicking thread may hold the trace's lock.
            if !thread::panicking() {
                trace_start("quit without Explorer", String::new);
            }
        }
    }

    /// A quit is under way: whether Explorer answers it, by `ping` unless it
    /// was found silent before.
    fn answers(&self, ping: impl FnOnce() -> bool) -> bool {
        self.quitting.store(true, Ordering::Relaxed);
        if !self.silent() && !ping() {
            self.note_unanswered();
        }
        !self.silent()
    }

    /// Make `call`, which waits on Explorer: here and with no limit outside a
    /// quit, for at most `bound` during one. `None` when it was not made or
    /// not answered.
    pub(super) fn make<Answer: Send + 'static>(
        &self,
        bound: Duration,
        call: impl FnOnce() -> Answer + Send + 'static,
    ) -> Option<Answer> {
        if !self.quitting.load(Ordering::Relaxed) {
            return Some(call());
        }
        if self.silent() {
            return None;
        }
        let made = made_within(bound, call);
        if made.is_none() {
            self.note_unanswered();
        }
        made
    }
}

/// Make `call` on a thread of its own and wait at most `bound` for it,
/// answering what is sent to this thread meanwhile. A thread still waiting
/// then is let go: the process's end stops it wherever it waits.
fn made_within<Answer: Send + 'static>(
    bound: Duration,
    call: impl FnOnce() -> Answer + Send + 'static,
) -> Option<Answer> {
    let event = Arc::new(CallEvent::create()?);
    let (sender, answers) = channel();
    let made = Arc::clone(&event);
    let began = Instant::now();
    let spawned = thread::Builder::new().name("explorer-quit".to_owned()).spawn(move || {
        if let Some(answer) = caught(call) {
            let _ = sender.send(answer);
        }
        drop(sender);
        made.signal();
    });
    spawned.ok()?;
    loop {
        match answers.try_recv() {
            Ok(answer) => return Some(answer),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {}
        }
        let left = bound.saturating_sub(began.elapsed());
        if left.is_zero() {
            return None;
        }
        event.rest(left);
    }
}

/// Hexway quits: whether Explorer answers now, asked at most
/// `QUIT_PING_LIMIT`. From the first call on, no call to Explorer's appbars
/// waits past its bound, and none is made once one went unanswered. With no
/// taskbar of Explorer's there is nobody to wait on. UI thread.
pub fn explorer_answers_quit() -> bool {
    QUIT.answers(|| {
        // Explorer may be waiting on a bar's answer as it lays out, so the
        // ping answers what is sent meanwhile.
        ExplorerTray::default().find().is_none_or(|tray| answers_ping(tray, QUIT_PING_LIMIT, SMTO_NORMAL))
    })
}

/// The bound of one appbar call during a quit.
pub(super) const QUIT_CALL_BOUND: Duration = TASKBAR_CALL_BOUND;

/// End this process at once with `code`, letting go of nothing. Only once
/// every writer has stopped, or ran out of its time.
pub fn end_process_now(code: u8) -> ! {
    // SAFETY: ends this process; no code of it runs after.
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), u32::from(code));
    }
    std::process::exit(i32::from(code))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ExplorerAtQuit;
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    const SHORT: Duration = Duration::from_millis(40);
    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn outside_a_quit_a_call_is_made_here_and_a_late_one_counts_for_nothing() {
        let explorer = ExplorerAtQuit::new();
        assert_eq!(explorer.make(Duration::ZERO, || thread::current().id()), Some(thread::current().id()));
        explorer.note_unanswered();
        assert!(!explorer.silent());
        assert_eq!(explorer.make(Duration::ZERO, || 7), Some(7), "no bound outside a quit");
    }

    #[test]
    fn a_quit_an_explorer_answers_makes_every_call_and_brings_its_answer_back() {
        let explorer = ExplorerAtQuit::new();
        assert!(explorer.answers(|| true));
        assert_eq!(explorer.make(LONG, || 3), Some(3));
        assert_eq!(explorer.make(LONG, || 4), Some(4));
        assert!(explorer.answers(|| true) && !explorer.silent());
    }

    #[test]
    fn a_quit_whose_ping_goes_unanswered_asks_explorer_nothing_more() {
        let explorer = ExplorerAtQuit::new();
        assert!(!explorer.answers(|| false));
        assert!(!explorer.answers(|| panic!("found silent already")));
        assert_eq!(explorer.make(LONG, || panic!("never made")), None::<u32>);
    }

    #[test]
    fn a_call_explorer_holds_up_is_let_go_at_its_bound_and_is_the_last() {
        let explorer = ExplorerAtQuit::new();
        assert!(explorer.answers(|| true), "it answered the ping, then froze");
        let (release, held) = channel::<()>();
        let stuck = explorer.make(SHORT, move || {
            let _ = held.recv();
        });
        assert_eq!(stuck, None, "the caller goes on while the call still waits");
        assert!(explorer.silent());
        assert_eq!(explorer.make(LONG, || panic!("never made")), None::<u32>);
        drop(release);
    }

    #[test]
    fn a_call_that_panics_ends_its_wait() {
        let explorer = ExplorerAtQuit::new();
        assert!(explorer.answers(|| true));
        assert_eq!(explorer.make(LONG, || -> u32 { panic!("the call itself fails") }), None);
    }
}
