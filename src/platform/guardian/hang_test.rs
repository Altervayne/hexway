//! A forced hang for checking a guardian by hand, in debug builds only: with
//! `HEXWAY_HANG_TEST` set to `ui` or `tray`, the first call on that thread
//! after the take blocks it for `HANG_FOR`, long enough for the guardian to
//! read it hung, then lets it go on, so its answering again is seen too. A
//! length in seconds may follow, as `ui:150`, to leave time for an answer.
//! A debug guardian only says a hang; `HEXWAY_HANG_ASK=1` has it ask as a
//! release guardian does, so the question can be seen. Release builds read
//! neither and never block.

/// The Hexway thread a forced hang blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HangTestThread {
    Ui,
    Tray,
}

/// Block this thread once, when `HEXWAY_HANG_TEST` names `thread`.
pub fn hang_for_test(thread: HangTestThread) {
    #[cfg(debug_assertions)]
    forced::hang_once(thread);
    #[cfg(not(debug_assertions))]
    let _ = thread;
}

/// Whether a debug guardian asks about a hang, as `HEXWAY_HANG_ASK` says.
/// Never in a release build, which always asks.
pub fn hang_ask_forced() -> bool {
    cfg!(debug_assertions) && std::env::var_os("HEXWAY_HANG_ASK").is_some_and(|value| value == "1")
}

#[cfg(debug_assertions)]
mod forced {
    // -- Std Imports --
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    // -- Crate Imports --
    use super::HangTestThread;

    /// How long the forced hang lasts unless the variable says: past the
    /// guardian's threshold and the time Windows takes to read a thread hung.
    const HANG_FOR: Duration = Duration::from_secs(40);
    /// The longest a forced hang may be asked to last.
    const LONGEST: u64 = 600;

    static UI_DONE: AtomicBool = AtomicBool::new(false);
    static TRAY_DONE: AtomicBool = AtomicBool::new(false);

    /// The value of `HEXWAY_HANG_TEST` that names `thread`.
    pub(super) fn name_of(thread: HangTestThread) -> &'static str {
        match thread {
            HangTestThread::Ui => "ui",
            HangTestThread::Tray => "tray",
        }
    }

    /// How long `value` asks `thread` to hang: its name alone for `HANG_FOR`,
    /// or its name and a length in seconds, up to `LONGEST`.
    pub(super) fn hang_length(value: &str, thread: HangTestThread) -> Option<Duration> {
        let (name, seconds) = match value.split_once(':') {
            Some((name, seconds)) => (name, Some(seconds.trim().parse::<u64>().ok()?)),
            None => (value, None),
        };
        if !name.trim().eq_ignore_ascii_case(name_of(thread)) {
            return None;
        }
        Some(seconds.map_or(HANG_FOR, |seconds| Duration::from_secs(seconds.clamp(1, LONGEST))))
    }

    pub(super) fn hang_once(thread: HangTestThread) {
        let length = std::env::var("HEXWAY_HANG_TEST").ok().and_then(|value| hang_length(&value, thread));
        let done = match thread {
            HangTestThread::Ui => &UI_DONE,
            HangTestThread::Tray => &TRAY_DONE,
        };
        if let Some(length) = length
            && !done.swap(true, Ordering::SeqCst)
        {
            eprintln!("hexway: HEXWAY_HANG_TEST blocks the {} thread for {} s", name_of(thread), length.as_secs());
            std::thread::sleep(length);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::forced::{hang_length, name_of};
    use super::{HangTestThread, hang_for_test};
    use std::time::Duration;

    #[test]
    fn each_thread_is_named_as_the_variable_says_and_none_blocks_unasked() {
        assert_eq!(name_of(HangTestThread::Ui), "ui");
        assert_eq!(name_of(HangTestThread::Tray), "tray");
        if std::env::var_os("HEXWAY_HANG_TEST").is_none() {
            let started = std::time::Instant::now();
            hang_for_test(HangTestThread::Ui);
            assert!(started.elapsed() < Duration::from_secs(5));
        }
    }

    #[test]
    fn a_hang_lasts_forty_seconds_unless_a_length_follows_the_thread() {
        assert_eq!(hang_length("ui", HangTestThread::Ui), Some(Duration::from_secs(40)));
        assert_eq!(hang_length("UI:150", HangTestThread::Ui), Some(Duration::from_secs(150)));
        assert_eq!(hang_length("tray:9000", HangTestThread::Tray), Some(Duration::from_secs(600)), "capped");
        assert_eq!(hang_length("tray:0", HangTestThread::Tray), Some(Duration::from_secs(1)));
        assert_eq!(hang_length("ui:150", HangTestThread::Tray), None, "another thread");
        assert_eq!(hang_length("ui:soon", HangTestThread::Ui), None, "a length that is no number");
    }
}
