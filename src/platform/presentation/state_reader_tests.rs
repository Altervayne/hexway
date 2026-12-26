//! The reader against a Windows that never answers, answers late or answers
//! at once; the process that ends while it waits; and the source, where
//! nothing else puts the question.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::UI::Shell::{QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_PRESENTATION_MODE};

// -- Crate Imports --
use super::state_asks::{ANSWER_BOUND, TRUSTED_WITHIN};
use super::state_reader::StateReader;
use crate::platform::worker_wakeup::WorkerPoster;

/// Far past anything here but a wait that never ends.
const LONG: Duration = Duration::from_secs(20);
/// Set in the process that ends with a question under way.
const ENDS_ASKING: &str = "HEXWAY_TEST_ENDS_ASKING";

/// Rest until `done`, which is a failure after `LONG`.
fn until(what: &str, done: impl Fn() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < LONG, "{what}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// Ask `reader` until `state` is what it last heard. Asked again each time: a
/// busy PC can hold one answer past the time it is trusted for.
fn until_heard(what: &str, reader: &'static StateReader, state: QUERY_USER_NOTIFICATION_STATE) {
    until(what, || {
        reader.ask(WorkerPoster::nowhere());
        reader.last() == Some(state)
    });
}

/// Never answers.
fn silent() -> Option<QUERY_USER_NOTIFICATION_STATE> {
    loop {
        thread::park();
    }
}

#[test]
fn a_question_that_never_returns_holds_up_no_ask_and_takes_no_second_thread() {
    static BEGUN: AtomicUsize = AtomicUsize::new(0);
    static READER: StateReader = StateReader::new(|| {
        BEGUN.fetch_add(1, Ordering::SeqCst);
        silent()
    });
    READER.ask(WorkerPoster::nowhere());
    until("the question never began", || BEGUN.load(Ordering::SeqCst) == 1);
    thread::sleep(ANSWER_BOUND);
    // An hour of minutes, and as many callers that want an answer at once:
    // were one to wait, it would wait for good.
    let (back, came_back) = std::sync::mpsc::channel();
    thread::spawn(move || {
        for _ in 0..60 {
            READER.ask(WorkerPoster::nowhere());
            assert_eq!((READER.last(), READER.now()), (None, None));
        }
        back.send(()).expect("the test waits");
    });
    assert_eq!(came_back.recv_timeout(LONG), Ok(()));
    assert_eq!(BEGUN.load(Ordering::SeqCst), 1, "one question, so one thread");
}

#[test]
fn a_caller_waits_for_the_bound_once_and_not_behind_a_question_already_late() {
    static READER: StateReader = StateReader::new(silent);
    let began = Instant::now();
    assert_eq!(READER.now(), None);
    let waited = began.elapsed();
    assert!(waited >= ANSWER_BOUND / 2 && waited < LONG, "{waited:?}");
    // The question may have begun a little after the caller did.
    thread::sleep(ANSWER_BOUND);
    // The quickest of ten: a busy PC can hold any one of them up.
    let quickest = (0..10).map(|_| {
        let began = Instant::now();
        assert_eq!(READER.now(), None);
        began.elapsed()
    });
    assert!(quickest.min().expect("ten") < ANSWER_BOUND / 2, "a caller waited again");
}

#[test]
fn asks_made_meanwhile_are_one_more_question_on_the_same_thread() {
    static STUCK: AtomicBool = AtomicBool::new(true);
    static THREADS: Mutex<Vec<ThreadId>> = Mutex::new(Vec::new());
    static ENDED: AtomicUsize = AtomicUsize::new(0);
    static READER: StateReader = StateReader::new(|| {
        THREADS.lock().expect("no panic holds it").push(thread::current().id());
        while STUCK.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(2));
        }
        ENDED.fetch_add(1, Ordering::SeqCst);
        Some(QUNS_BUSY)
    });
    let begun = || THREADS.lock().expect("no panic holds it").len();
    READER.ask(WorkerPoster::nowhere());
    until("the question never began", || begun() == 1);
    (0..20).for_each(|_| READER.ask(WorkerPoster::nowhere()));
    assert_eq!(begun(), 1, "one under way");
    STUCK.store(false, Ordering::SeqCst);
    until("the asks made meanwhile were lost", || ENDED.load(Ordering::SeqCst) == 2);
    // A third question would begin at once.
    thread::sleep(ANSWER_BOUND);
    let threads = THREADS.lock().expect("no panic holds it").clone();
    assert_eq!(threads.len(), 2, "twenty asks, one question");
    assert_eq!(threads[0], threads[1]);
}

#[test]
fn a_busy_that_came_after_a_second_is_not_taken_and_the_next_answer_is() {
    static SLOW: AtomicBool = AtomicBool::new(false);
    static STATE: AtomicI32 = AtomicI32::new(QUNS_PRESENTATION_MODE.0);
    static ENDED: AtomicUsize = AtomicUsize::new(0);
    static READER: StateReader = StateReader::new(|| {
        if SLOW.load(Ordering::SeqCst) {
            thread::sleep(TRUSTED_WITHIN + ANSWER_BOUND);
        }
        ENDED.fetch_add(1, Ordering::SeqCst);
        Some(QUERY_USER_NOTIFICATION_STATE(STATE.load(Ordering::SeqCst)))
    });
    until_heard("no first answer", &READER, QUNS_PRESENTATION_MODE);
    // Any question left over from the first asks still says presenting.
    let settled = || READER.now().is_some();
    until("the first asks never ended", settled);
    thread::sleep(ANSWER_BOUND);
    let before = ENDED.load(Ordering::SeqCst);
    SLOW.store(true, Ordering::SeqCst);
    STATE.store(QUNS_BUSY.0, Ordering::SeqCst);
    READER.ask(WorkerPoster::nowhere());
    until("the slow answer never came", || ENDED.load(Ordering::SeqCst) > before);
    thread::sleep(ANSWER_BOUND);
    assert_eq!(READER.last(), Some(QUNS_PRESENTATION_MODE), "still presenting");
    SLOW.store(false, Ordering::SeqCst);
    until_heard("the next answer was not taken", &READER, QUNS_BUSY);
}

#[test]
fn a_question_that_panics_is_no_answer_and_the_next_one_goes() {
    static FIRST: AtomicBool = AtomicBool::new(true);
    static READER: StateReader = StateReader::new(|| {
        assert!(!FIRST.swap(false, Ordering::SeqCst), "the first question fails");
        Some(QUNS_BUSY)
    });
    READER.ask(WorkerPoster::nowhere());
    until("the first question never went", || !FIRST.load(Ordering::SeqCst));
    until_heard("the reader ended with it", &READER, QUNS_BUSY);
}

#[test]
fn a_caller_leaves_with_its_question_when_that_fails_and_when_no_thread_puts_it() {
    static FAILS: StateReader = StateReader::new(|| None);
    static STARTS: AtomicUsize = AtomicUsize::new(0);
    static NO_THREAD: StateReader = StateReader::starting_with(
        || Some(QUNS_BUSY),
        |_| {
            STARTS.fetch_add(1, Ordering::SeqCst);
            Err(std::io::Error::other("no thread to spare"))
        },
    );
    // The quickest of ten: a busy PC can hold any one of them up.
    for reader in [&FAILS, &NO_THREAD] {
        let waits = (0..10).map(|_| {
            let began = Instant::now();
            assert_eq!(reader.now(), None);
            began.elapsed()
        });
        assert!(waits.min().expect("ten") < ANSWER_BOUND / 2, "a caller waited for an answer that cannot come");
    }
    assert_eq!(STARTS.load(Ordering::SeqCst), 10, "tried again at each ask");
}

#[test]
fn after_a_dropped_answer_windows_is_asked_once_more_with_nobody_asking() {
    static BEGUN: AtomicUsize = AtomicUsize::new(0);
    static READER: StateReader = StateReader::new(|| {
        // The first two find Explorer frozen.
        if BEGUN.fetch_add(1, Ordering::SeqCst) < 2 {
            thread::sleep(TRUSTED_WITHIN + ANSWER_BOUND);
        }
        Some(QUNS_PRESENTATION_MODE)
    });
    READER.ask(WorkerPoster::nowhere());
    until("never asked again", || BEGUN.load(Ordering::SeqCst) == 2);
    // The second is dropped as well, and a third would follow it at once.
    thread::sleep(TRUSTED_WITHIN * 2);
    assert_eq!((BEGUN.load(Ordering::SeqCst), READER.last()), (2, None), "a lasting freeze is not asked in a loop");
    READER.ask(WorkerPoster::nowhere());
    until("the next ask was lost", || READER.last() == Some(QUNS_PRESENTATION_MODE));
}

/// This test's program runs it a second time, and that process ends with its
/// question unanswered.
#[test]
fn a_process_ends_in_time_with_a_question_unanswered() {
    static BEGUN: AtomicBool = AtomicBool::new(false);
    static READER: StateReader = StateReader::new(|| {
        BEGUN.store(true, Ordering::SeqCst);
        silent()
    });
    if std::env::var_os(ENDS_ASKING).is_some() {
        READER.ask(WorkerPoster::nowhere());
        until("the question never began", || BEGUN.load(Ordering::SeqCst));
        std::process::exit(7);
    }
    let name = "platform::presentation::state_reader_tests::a_process_ends_in_time_with_a_question_unanswered";
    let program = std::env::current_exe().expect("this test's program");
    let mut ending = Command::new(program).args([name, "--exact"]).env(ENDS_ASKING, "1").spawn().expect("it starts");
    let began = Instant::now();
    let status = loop {
        if let Some(status) = ending.try_wait().expect("its state") {
            break status;
        }
        if began.elapsed() > LONG {
            let _ = ending.kill();
            panic!("the unanswered question kept the process");
        }
        thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(status.code(), Some(7), "it asked, then ended");
}

/// The files under `src` that hold `text`.
fn files_with(text: &str) -> Vec<PathBuf> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    crate::line_cap::rust_files_under(&source, &mut files);
    files.retain(|file| std::fs::read_to_string(file).expect("source file is readable").contains(text));
    files.iter().map(|file| file.strip_prefix(&source).expect("under src").to_path_buf()).collect()
}

#[test]
fn only_the_reader_s_thread_puts_the_question_to_windows() {
    let reader = include_str!("state_reader.rs");
    // Spelled in two, so this file does not hold it.
    let call = concat!("SHQueryUser", "NotificationState");
    assert_eq!(files_with(call), [Path::new("platform/presentation/state_reader.rs")]);
    assert_eq!(reader.matches(&format!("{call}()")).count(), 1);
    let facade = include_str!("../presentation.rs");
    let named = facade.matches("query_windows").count();
    assert_eq!((named, facade.matches("StateReader::new(query_windows)").count()), (2, 1), "imported and handed over, never called");
    let (_, run) = reader.split_once("    fn run(&self) {").expect("the thread's loop");
    assert_eq!(reader.matches("self.query").count(), 1);
    assert!(run.contains("let query = self.query;"), "called on the thread alone");
    assert!(!reader.contains("JoinHandle") && !reader.contains(".join("), "nothing can wait for the thread");
}

#[test]
fn the_minute_the_start_and_the_screens_wait_for_nothing() {
    // The callers that wait for the bound, each for a presented screen.
    // Start's lists are none: Start waited already as it opened.
    let mut waiting = files_with("presenting_now");
    waiting.retain(|file| file.starts_with("app"));
    waiting.sort();
    let expected = ["flyout/jump_menu.rs", "hexboard/panel_feed.rs", "screen_tool/snap_chip_edit.rs"];
    assert_eq!(waiting, expected.map(|file| Path::new("app/state").join(file)));
    let quiet = include_str!("../../app/state/status/quiet_side.rs");
    let quiet = quiet.split("#[cfg(test)]").next().expect("its code");
    assert_eq!(quiet.matches("self.ask_presenting();").count(), 2, "each new minute, and each fullscreen or display change");
    assert_eq!(quiet.matches("= presenting_last();").count(), 2, "as it asks, and once Windows answered");
}
