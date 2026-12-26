//! The watch's loop played by a test: a fake clipboard, and a script of what
//! each wait answers and what happens to the clipboard meanwhile.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::fake_clipboard::{AT_START, FakeClipboard};
use super::owner::Origin;
use super::read::{Capture, CapturedFormat};
use super::source::ClipboardFormat;
use super::watch_loop::{ChangeWait, Woken, watch_clipboard};
use super::{Shared, WatchRules, WriteAnswer, WriteFailure, WriteOrder};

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
    pub(super) written: Vec<WriteAnswer>,
    pub(super) limits: Vec<Option<Duration>>,
    /// A copy was kept out by its own program.
    pub(super) withheld: bool,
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

/// The watch over `clipboard`, which held number `AT_START` as it began, of
/// the program that owns it.
pub(super) fn watch(shared: &Arc<Shared>, clipboard: &FakeClipboard, steps: Vec<Step<'_>>) -> Watched {
    let script = Script { clipboard, steps: RefCell::new(steps), limits: RefCell::default() };
    let wakes = Cell::new(0);
    let wake = |_| {
        assert!(!clipboard.is_open(), "the clipboard closes before anyone hears of it");
        wakes.set(wakes.get() + 1);
    };
    let mut origin = Origin::default();
    origin.note(clipboard);
    watch_clipboard(shared, (clipboard, clipboard), &script, &wake, (AT_START, origin));
    assert!(!clipboard.is_open(), "an open is always closed");
    let taken = shared.queue.lock().unwrap().take();
    let written = std::mem::take(&mut *shared.written.lock().unwrap());
    let (wakes, limits) = (wakes.get(), script.limits.into_inner());
    Watched { captures: taken.captures, dropped: taken.dropped, wakes, written, limits, withheld: taken.withheld.is_some() }
}

pub(super) fn watch_one(rules: WatchRules, clipboard: &FakeClipboard) -> Watched {
    clipboard.copy_anew();
    watch(&Shared::with_rules(rules), clipboard, vec![changed(), quiet()])
}

/// Longer than any test here takes.
const LATER: Duration = Duration::from_secs(600);

pub(super) fn asked<'a>() -> Step<'a> {
    (Woken::Asked, Box::new(|| {}))
}

pub(super) fn order(serial: u64, formats: &[(ClipboardFormat, &[u8])]) -> WriteOrder {
    let formats = formats.iter().map(|(format, bytes)| CapturedFormat { format: *format, bytes: bytes.to_vec() }).collect();
    WriteOrder { serial, item: 90 + serial, formats, since: 1, until: Instant::now() + LATER }
}

pub(super) fn text_order(serial: u64) -> WriteOrder {
    order(serial, &[(ClipboardFormat::Text, b"a\0")])
}

pub(super) fn ordering(order: WriteOrder) -> Arc<Shared> {
    let shared = Shared::with_rules(keeping_all());
    *shared.write.lock().unwrap() = Some(order);
    shared
}

pub(super) fn failed(serial: u64, failure: WriteFailure) -> [WriteAnswer; 1] {
    [WriteAnswer { serial, item: 90 + serial, result: Err(failure) }]
}

/// The orders whose item is on the clipboard, or was until the next.
pub(super) fn written(watched: &Watched) -> Vec<u64> {
    let there = |answer: &&WriteAnswer| answer.result.is_ok_and(|sequence| sequence != 0);
    watched.written.iter().filter(there).map(|answer| answer.serial).collect()
}

/// The texts captured, the items put back among them left out.
pub(super) fn texts(watched: &Watched) -> Vec<&[u8]> {
    watched.captures.iter().flat_map(|capture| &capture.formats).map(|format| &format.bytes[..]).collect()
}
