//! The one owner of "Hexway hides the Windows taskbar". A take notes the hold
//! here; whoever gives the taskbar back takes the hold out first, so the
//! give-back runs once, however Hexway ends: quitting, a close from outside,
//! turning the switch off, the session ending, or a panic (a panic hook,
//! then the guard's drop while the stack unwinds). The slot is shared
//! between threads, and the guard's hands show the taskbar without waiting
//! on Explorer, so a panic on a worker gives it back as surely as one on the
//! UI thread. The tray's own threads are the exception: they hold up the
//! tray window the shell would ask, so their panic ends the tray instead,
//! and the UI thread gives the taskbar back once that window is gone. Holding nothing, every one of
//! them does nothing; one that gave it back wakes the UI thread, which
//! follows. What ends the process without running its code (Task
//! Manager's End task, a hard crash, a hang ended from outside, power lost)
//! is settled by the next start from the record.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use std::thread;

// -- Crate Imports --
use super::failure_lines::give_back_detail;
use super::process_hands::ProcessHands;
use super::way_back::{GiveBack, ShellHands, WayBack, give_back, original_of};
use crate::config::{Hold, RestoreFile};
use crate::platform::{ShellWorkMark, SystemEvent, TRAY_THREAD_NAMES, WorkerPoster, end_any_peek, say_hold_tally, trace_start};

/// A hold in place, with where its record lives and the installation it is
/// recorded for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct Held {
    pub(in crate::app) hold: Hold,
    pub(in crate::app) record: PathBuf,
    pub(in crate::app) installation: String,
}

/// Where the hold is kept, at most one, whom to wake when the guard gives
/// it back, and how many threads are giving one back now.
pub(in crate::app) struct HeldSlot(Mutex<Option<Held>>, Mutex<Option<WorkerPoster>>, AtomicUsize);

/// A give-back under way, over when dropped.
struct GivingBack<'a>(&'a AtomicUsize);

impl<'a> GivingBack<'a> {
    fn begin(under_way: &'a AtomicUsize) -> GivingBack<'a> {
        under_way.fetch_add(1, Ordering::SeqCst);
        GivingBack(under_way)
    }
}

impl Drop for GivingBack<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl HeldSlot {
    pub(in crate::app) const fn new() -> HeldSlot {
        HeldSlot(Mutex::new(None), Mutex::new(None), AtomicUsize::new(0))
    }

    /// Keep `poster`, which wakes the UI thread when the guard gives the
    /// hold back.
    pub(in crate::app) fn wake_through(&self, poster: WorkerPoster) {
        *self.1.lock().unwrap_or_else(PoisonError::into_inner) = Some(poster);
    }

    /// Wake the UI thread with `SystemEvent::HoldGivenBack`: the guard gave
    /// the hold back, and the app follows. Returns whether a wake was posted.
    pub(in crate::app) fn wake_given_back(&self) -> bool {
        let poster = *self.1.lock().unwrap_or_else(PoisonError::into_inner);
        poster.is_some_and(|poster| poster.post_signal(SystemEvent::HoldGivenBack).is_ok())
    }

    /// The slot, even after a panic elsewhere left its lock poisoned: the
    /// hold must still be reachable to give the taskbar back.
    fn slot(&self) -> MutexGuard<'_, Option<Held>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(in crate::app) fn note(&self, held: Held) {
        *self.slot() = Some(held);
    }

    /// Take the hold out: the caller gives the taskbar back.
    pub(in crate::app) fn take(&self) -> Option<Held> {
        self.slot().take()
    }

    pub(in crate::app) fn holds(&self) -> bool {
        self.slot().is_some()
    }

    /// Whether this process's record is spoken for: a hold is kept, or a
    /// thread that took it out is still giving it back.
    pub(in crate::app) fn stands(&self) -> bool {
        // Read under the slot's lock, which a give-back begins under.
        let slot = self.slot();
        slot.is_some() || self.2.load(Ordering::SeqCst) > 0
    }

    /// Note in the record, with the hands `hands_for` makes for the hold, that
    /// the hold kept ends as `way`, and keep it: its give-back comes next.
    /// Returns whether one is kept.
    pub(in crate::app) fn note_end_with<Hands: ShellHands>(&self, way: WayBack, hands_for: impl FnOnce(&Held) -> Hands) -> bool {
        // Not written under the slot's lock, which a panic there would ask for.
        let held = self.slot().clone();
        held.map(|held| hands_for(&held).note_end(way.last_end())).is_some()
    }

    /// Give the taskbar back with the hands `hands_for` makes for the hold,
    /// as `way`, when a hold is kept.
    pub(in crate::app) fn give_back_with<Hands: ShellHands>(
        &self,
        way: WayBack,
        hands_for: impl FnOnce(&Held) -> Hands,
    ) -> Option<GiveBack> {
        let mut slot = self.slot();
        let held = slot.take()?;
        let _giving_back = GivingBack::begin(&self.2);
        drop(slot);
        let mut hands = hands_for(&held);
        let live = hands.taskbar_state();
        Some(give_back(&mut hands, Some(original_of(&held.hold, live)), way.last_end()))
    }
}

/// The hold of this process.
pub(in crate::app) static HELD: HeldSlot = HeldSlot::new();

/// The panic hook is set once.
static HOOK: Once = Once::new();

/// The guard's own hands for `held`.
fn hands_of(held: &Held) -> ProcessHands {
    ProcessHands::new(RestoreFile::new(held.record.clone()), held.installation.clone())
}

/// The session ends: the record says so before anything asks or waits for
/// Explorer, so a Hexway Windows ends before the taskbar is back still counts
/// as signed out, whoever settles the hold. Only once Windows says it ends for
/// certain, and only right before the give-back, which writes the release: a
/// Hexway that outlives this holds nothing the note could speak for.
pub(in crate::app) fn note_session_end() {
    HELD.note_end_with(WayBack::SessionEnd, hands_of);
}

/// Give the taskbar back as `way` with the guard's own hands, when a hold is
/// kept: the record's file, and Explorer told to gather the tray's icons.
pub(in crate::app) fn restore_held(way: WayBack) -> Option<GiveBack> {
    let _giving_back = HELD.holds().then(ShellWorkMark::begin);
    let back = HELD.give_back_with(way, hands_of)?;
    // A panic can come while its thread holds the trace's lock: a panicking
    // thread writes no line, and the app's follow-up says the give-back.
    if !thread::panicking() {
        trace_start("given back", || give_back_detail(way, back, false));
        say_hold_tally();
    }
    // The app follows at once, not at its next second.
    HELD.wake_given_back();
    Some(back)
}

/// Whether a panic on the thread named `name` gives the taskbar back. Not on
/// the tray's own threads: the shell would ask Hexway's tray window, which
/// they hold up. Their panic ends the tray's loop instead, and the UI thread
/// gives the taskbar back once that window is gone.
pub(in crate::app) fn restores_on_thread(name: Option<&str>) -> bool {
    !name.is_some_and(|name| TRAY_THREAD_NAMES.contains(&name))
}

/// Give the taskbar back when a thread panics, before any other panic
/// handling runs, but on the tray's own threads; on any thread, bring back
/// the windows a card's peek faded.
pub(in crate::app) fn restore_on_panic() {
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            // A panic may abort at a window procedure's boundary, where no
            // drop runs: a window peeked from a card comes back here.
            end_any_peek();
            if restores_on_thread(thread::current().name()) {
                restore_held(WayBack::Panic);
            }
            previous(info);
        }));
    });
}

/// How a guard dropped without a give-back before it ends: by a panic, or
/// by a way out that skipped the quit steps.
pub(in crate::app) fn way_on_drop(panicking: bool) -> WayBack {
    if panicking { WayBack::Panic } else { WayBack::Quit }
}

/// Gives the taskbar back as it drops, when nothing did before.
#[derive(Default)]
pub(in crate::app) struct RestoreGuard;

impl Drop for RestoreGuard {
    fn drop(&mut self) {
        restore_held(way_on_drop(thread::panicking()));
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Held, HeldSlot, restores_on_thread, way_on_drop};
    use crate::app::takeover::way_back::WayBack;
    use crate::app::takeover::recorder_harness::Recorder;
    use crate::config::Hold;

    fn held() -> Held {
        Held {
            hold: Hold { owner_id: 1, owner_started: 1, before: 0, applied: 1, taken_at: 0 },
            record: "shell-restore.ini".into(),
            installation: "5d1f0c8a93b7e214".to_owned(),
        }
    }

    #[test]
    fn the_taskbar_is_given_back_once_whoever_asks_first() {
        let slot = HeldSlot::new();
        assert!(slot.give_back_with(WayBack::Quit, |_| Recorder::default()).is_none(), "nothing held, nothing done");
        slot.note(held());
        assert!(slot.holds());
        let mut steps = Vec::new();
        let back = slot.give_back_with(WayBack::Panic, |_| Recorder { state: Some(1), ..Recorder::default() });
        assert!(back.is_some_and(|back| back.put_back && back.recorded));
        assert!(!slot.holds());
        let again = slot.give_back_with(WayBack::SessionEnd, |_| {
            steps.push("made");
            Recorder::default()
        });
        assert!(again.is_none() && steps.is_empty(), "the second way out finds it done");
    }

    #[test]
    fn a_hold_being_given_back_still_stands_until_it_is_done_or_its_thread_panics() {
        let slot = HeldSlot::new();
        assert!(!slot.stands());
        slot.note(held());
        assert!(slot.stands());
        slot.give_back_with(WayBack::Panic, |_| {
            assert!(!slot.holds() && slot.stands(), "out of the slot, not given back yet");
            Recorder { state: Some(1), ..Recorder::default() }
        });
        assert!(!slot.stands());
        slot.note(held());
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            slot.give_back_with(WayBack::Panic, |_| -> Recorder { panic!("the give-back itself fails") })
        }));
        assert!(failed.is_err() && !slot.stands(), "no take is refused for ever");
    }

    #[test]
    fn a_taken_hold_is_the_takers_to_give_back() {
        let slot = HeldSlot::new();
        slot.note(held());
        assert_eq!(slot.take(), Some(held()));
        assert!(slot.take().is_none());
    }

    #[test]
    fn a_guard_dropped_by_a_panic_records_a_crash_and_otherwise_a_clean_end() {
        assert_eq!(way_on_drop(true), WayBack::Panic);
        assert_eq!(WayBack::Panic.last_end(), crate::config::LastEnd::Crash);
        assert_eq!(way_on_drop(false), WayBack::Quit);
        assert_eq!(WayBack::Quit.last_end(), crate::config::LastEnd::Clean);
    }

    #[test]
    fn a_panic_on_a_worker_thread_gives_the_taskbar_back() {
        let slot = std::sync::Arc::new(HeldSlot::new());
        slot.note(held());
        let worker = std::sync::Arc::clone(&slot);
        let back = std::thread::spawn(move || worker.give_back_with(WayBack::Panic, |_| Recorder { state: Some(1), ..Recorder::default() }))
            .join()
            .expect("the thread ran");
        assert!(back.is_some_and(|back| back.put_back), "a thread other than the UI thread");
        assert!(!slot.holds());
    }

    #[test]
    fn the_tray_s_own_threads_never_give_the_taskbar_back() {
        assert!(!restores_on_thread(Some("tray")), "it holds up the window the shell would ask");
        assert!(!restores_on_thread(Some("tray-forward")));
        assert!(restores_on_thread(Some("main")));
        assert!(restores_on_thread(Some("sound")));
        assert!(restores_on_thread(None), "an unnamed thread");
        assert!(restores_on_thread(Some("tray-forwarder")), "only the tray's two by their exact names");
    }

    #[test]
    fn a_poisoned_slot_still_gives_the_hold_up() {
        let slot = std::sync::Arc::new(HeldSlot::new());
        slot.note(held());
        let poisoner = std::sync::Arc::clone(&slot);
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.0.lock();
            panic!("a panic while the slot is held");
        })
        .join();
        assert_eq!(slot.take(), Some(held()));
    }
}
