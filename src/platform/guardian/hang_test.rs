//! A forced hang for checking a guardian by hand, in debug builds only: with
//! `HEXWAY_HANG_TEST` set to `ui` or `tray`, the first call on that thread
//! after the take blocks it for `HANG_FOR`, long enough for the guardian to
//! read it hung, then lets it go on, so its answering again is seen too.
//! Release builds read nothing and never block.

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

#[cfg(debug_assertions)]
mod forced {
    // -- Std Imports --
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    // -- Crate Imports --
    use super::HangTestThread;

    /// How long the forced hang lasts: past the guardian's threshold and the
    /// time Windows takes to read a thread hung.
    const HANG_FOR: Duration = Duration::from_secs(40);

    static UI_DONE: AtomicBool = AtomicBool::new(false);
    static TRAY_DONE: AtomicBool = AtomicBool::new(false);

    /// The value of `HEXWAY_HANG_TEST` that names `thread`.
    pub(super) fn name_of(thread: HangTestThread) -> &'static str {
        match thread {
            HangTestThread::Ui => "ui",
            HangTestThread::Tray => "tray",
        }
    }

    pub(super) fn hang_once(thread: HangTestThread) {
        let asked = std::env::var("HEXWAY_HANG_TEST").is_ok_and(|value| value.eq_ignore_ascii_case(name_of(thread)));
        let done = match thread {
            HangTestThread::Ui => &UI_DONE,
            HangTestThread::Tray => &TRAY_DONE,
        };
        if asked && !done.swap(true, Ordering::SeqCst) {
            eprintln!("hexway: HEXWAY_HANG_TEST blocks the {} thread for {} s", name_of(thread), HANG_FOR.as_secs());
            std::thread::sleep(HANG_FOR);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::forced::name_of;
    use super::{HangTestThread, hang_for_test};

    #[test]
    fn each_thread_is_named_as_the_variable_says_and_none_blocks_unasked() {
        assert_eq!(name_of(HangTestThread::Ui), "ui");
        assert_eq!(name_of(HangTestThread::Tray), "tray");
        if std::env::var_os("HEXWAY_HANG_TEST").is_none() {
            let started = std::time::Instant::now();
            hang_for_test(HangTestThread::Ui);
            assert!(started.elapsed() < std::time::Duration::from_secs(5));
        }
    }
}
