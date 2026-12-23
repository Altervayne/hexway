//! The watch's loop played by a test: a fake clipboard, and a script of what
//! each wait answers and what happens to the clipboard meanwhile.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::Duration;

// -- Crate Imports --
use super::fake_clipboard::{AT_START, FakeClipboard};
use super::read::Capture;
use super::watch_loop::{ChangeWait, Woken, watch_clipboard};
use super::{Shared, WatchRules};

pub(super) const VAULT: &str = r"C:\Program Files\Vault\Vault.exe";
pub(super) const NOTEPAD: &str = r"C:\Windows\notepad.exe";
/// `ERROR_ACCESS_DENIED`: another program has the clipboard open.
pub(super) const HELD: u32 = 5;

/// One wait's answer, and what happens to the clipboard during it.
pub(super) type Step<'a> = (Woken, Box<dyn Fn() + 'a>);

pub(super) fn changed<'a>() -> Step<'a> {
    (Woken::Changed, Box::new(|| {}))
}

pub(super) fn quiet<'a>() -> Step<'a> {
    (Woken::TimedOut, Box::new(|| {}))
}

/// Plays its steps, then stops the watch.
struct Script<'a> {
    clipboard: &'a FakeClipboard,
    steps: RefCell<Vec<Step<'a>>>,
    limits: RefCell<Vec<Option<Duration>>>,
}

impl ChangeWait for Script<'_> {
    fn wait(&self, limit: Option<Duration>) -> Woken {
        assert!(!self.clipboard.is_open(), "the clipboard is never open during a wait");
        self.limits.borrow_mut().push(limit);
        let mut steps = self.steps.borrow_mut();
        if steps.is_empty() {
            return Woken::Stopped;
        }
        let (woken, during) = steps.remove(0);
        drop(steps);
        during();
        woken
    }
}

pub(super) struct Watched {
    pub(super) captures: Vec<Capture>,
    pub(super) dropped: u64,
    pub(super) wakes: usize,
    pub(super) limits: Vec<Option<Duration>>,
}

pub(super) fn keeping_all() -> WatchRules {
    WatchRules {
        keep_rich: true,
        keep_images: true,
        keep_files: true,
        most_item_bytes: 1000,
        ..WatchRules::default()
    }
}

pub(super) fn excluding() -> WatchRules {
    WatchRules { excluded: vec!["vault.exe".to_owned()], ..keeping_all() }
}

/// The watch over `clipboard`, which held number `AT_START` as it began.
pub(super) fn watch(shared: &Arc<Shared>, clipboard: &FakeClipboard, steps: Vec<Step<'_>>) -> Watched {
    let script = Script { clipboard, steps: RefCell::new(steps), limits: RefCell::default() };
    let wakes = Cell::new(0);
    let wake = || {
        assert!(!clipboard.is_open(), "the clipboard closes before anyone hears of it");
        wakes.set(wakes.get() + 1);
    };
    watch_clipboard(shared, clipboard, &script, &wake, AT_START);
    assert!(!clipboard.is_open(), "an open is always closed");
    let taken = shared.queue.lock().unwrap().take();
    Watched { captures: taken.captures, dropped: taken.dropped, wakes: wakes.get(), limits: script.limits.into_inner() }
}

pub(super) fn watch_one(rules: WatchRules, clipboard: &FakeClipboard) -> Watched {
    clipboard.copy_anew();
    watch(&Shared::with_rules(rules), clipboard, vec![changed(), quiet()])
}

