//! The clipboard watch as Hexway hosts it: it runs only while Hexboard's file
//! says to record and recording is not paused, never in a module's own
//! program, and follows the file's rules while it runs. What it captures goes
//! to the history's store (`store_host`).

// -- Std Imports --
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::history_model::HistoryModel;
use super::panel_feed::BoardSide;
use super::paste::{Paste, PasteTarget};
use super::store_worker::StoreWorker;
use crate::app::standalone::AppRole;
use crate::config::{Exclusion, HexboardSettings, Pause};
use crate::platform::{Captures, ClipboardWatch, WatchOrder, WatchRefused, WatchRules, WriteAnswer, WriteOrder};

/// A running watch, as the host drives it.
pub(super) trait Watching {
    fn follow_rules(&self, rules: WatchRules);
    /// Whether it found it cannot listen.
    fn has_failed(&self) -> bool;
    /// End it without waiting; nothing of it is delivered after.
    fn let_go(self: Box<Self>);
    /// Read the clipboard if it changed since the watch last looked.
    fn look(&self);
    /// Take the captures waiting.
    fn take_captures(&self) -> Captures;
    /// Put an item on the clipboard, in place of one still waiting for it.
    fn write(&self, order: WriteOrder);
    /// How the writes since the last take ended.
    fn take_written(&self) -> Vec<WriteAnswer>;
    fn signal_stop(&self);
    fn finish_by(&mut self, deadline: Instant);
}

impl Watching for ClipboardWatch {
    fn follow_rules(&self, rules: WatchRules) {
        self.set_rules(rules);
    }

    fn has_failed(&self) -> bool {
        ClipboardWatch::has_failed(self)
    }

    fn let_go(self: Box<Self>) {
        ClipboardWatch::let_go(*self);
    }

    fn look(&self) {
        self.order(WatchOrder::Look);
    }

    fn take_captures(&self) -> Captures {
        ClipboardWatch::take_captures(self)
    }

    fn write(&self, order: WriteOrder) {
        ClipboardWatch::write(self, order);
    }

    fn take_written(&self) -> Vec<WriteAnswer> {
        ClipboardWatch::take_written(self)
    }

    fn signal_stop(&self) {
        ClipboardWatch::signal_stop(self);
    }

    fn finish_by(&mut self, deadline: Instant) {
        ClipboardWatch::finish_by(self, deadline);
    }
}

/// Whether `pause` holds at `now`, in UTC milliseconds since 1970.
fn pauses(pause: Pause, now: u64) -> bool {
    match pause {
        Pause::Off => false,
        Pause::On => true,
        Pause::Until(moment) => now < moment,
    }
}

/// The rules the watch runs under, `None` when it must not run. `pause` is
/// `None` until it has been read.
pub(super) fn wanted_rules(
    role: AppRole,
    settings: &HexboardSettings,
    exclusions: &[Exclusion],
    pause: Option<Pause>,
    now: u64,
) -> Option<WatchRules> {
    let paused = pause.is_none_or(|pause| pauses(pause, now));
    if role.is_module() || !settings.capture || paused {
        return None;
    }
    Some(WatchRules {
        paused: false,
        keep_rich: settings.keep_rich,
        keep_images: settings.keep_images,
        keep_files: settings.keep_files,
        most_item_bytes: usize::try_from(u64::from(settings.item_limit_mb()) << 20).unwrap_or(usize::MAX),
        excluded: exclusions.iter().map(|exclusion| exclusion.process.clone()).collect(),
    })
}

/// What Hexway keeps of the clipboard history.
#[derive(Default)]
pub(in crate::app::state) struct HexboardSide {
    pub(super) watch: Option<Box<dyn Watching>>,
    /// Puts an item on the clipboard while no watch runs, and records nothing.
    pub(super) writer: Option<Box<dyn Watching>>,
    /// The window in front before Hexway took the focus.
    pub(super) paste_target: Option<PasteTarget>,
    pub(super) paste: Option<Paste>,
    /// The last paste, so an answer to an older one is let go.
    pub(super) paste_serial: u64,
    /// The store's worker, while the file says to record or did.
    pub(super) store: Option<StoreWorker>,
    /// When a store that ended, or a right to record another Hexway has, is
    /// tried again.
    pub(super) retry_at: Option<Instant>,
    /// Whether the timer of the index's next write runs.
    pub(super) save_armed: bool,
    /// What the panel keeps of its own.
    pub(super) board: BoardSide,
    /// The list as the store last gave it.
    pub(super) model: Option<Arc<HistoryModel>>,
    /// `None` until read, and nothing is watched before.
    pub(super) pause: Option<Pause>,
    /// A pause the file does not hold, since it could not be saved.
    pub(super) unsaved_pause: Option<Pause>,
    /// A quit began: the watch is ending and no other starts.
    pub(super) quitting: bool,
}

impl HexboardSide {
    /// Run the watch under `rules`, started by `start`, or let it go when
    /// there are none. Nothing here waits for a thread. A watch that did not
    /// start, or cannot listen, is tried again at the next call.
    pub(super) fn follow(
        &mut self,
        rules: Option<WatchRules>,
        start: impl FnOnce(WatchRules) -> Result<Box<dyn Watching>, WatchRefused>,
    ) {
        if self.quitting {
            return;
        }
        match (rules, &self.watch) {
            (Some(rules), Some(watch)) if !watch.has_failed() => watch.follow_rules(rules),
            (Some(rules), _) => {
                self.release();
                match start(rules) {
                    Ok(watch) => self.watch = Some(watch),
                    Err(refused) => eprintln!("hexway: the clipboard is not recorded: {refused}"),
                }
            }
            (None, _) => self.release(),
        }
    }

    /// Let the watch go. One that is putting an item on the clipboard records
    /// nothing more, and stays as the writer until that is answered for.
    pub(super) fn release(&mut self) {
        let Some(watch) = self.watch.take() else {
            return;
        };
        if self.is_writing() && self.writer.is_none() && !watch.has_failed() {
            watch.follow_rules(WatchRules { paused: true, ..WatchRules::default() });
            self.writer = Some(watch);
        } else {
            watch.let_go();
        }
    }

    /// A quit began: nothing is pasted any more, and the watch stops reading
    /// and is kept for `finish_by`.
    pub(super) fn end_watch_for_quit(&mut self) {
        self.quitting = true;
        self.paste = None;
        for watch in self.watch.iter().chain(&self.writer) {
            watch.follow_rules(WatchRules { paused: true, ..WatchRules::default() });
            watch.signal_stop();
        }
    }

    /// Take the pause the file holds. One that could not be saved there still
    /// holds when it is the stricter.
    pub(super) fn take_read_pause(&mut self, read: Pause) {
        self.pause = Some(self.unsaved_pause.map_or(read, |unsaved| unsaved.stricter(read)));
    }

    /// Pause as asked though the file could not be written. `Pause::Off` lets
    /// an earlier one go, as a save that worked does.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app changes the pause yet"))]
    pub(super) fn hold_unsaved_pause(&mut self, pause: Pause) {
        self.unsaved_pause = Some(pause);
        self.pause = Some(pause);
    }

    /// A timed pause ran out by `now`. Returns whether one did.
    pub(super) fn end_pause(&mut self, now: u64) -> bool {
        let ran_out = matches!(self.pause, Some(pause @ Pause::Until(_)) if !pauses(pause, now));
        if ran_out {
            self.pause = Some(Pause::Off);
        }
        ran_out
    }

    /// Have a running watch look at what changed unseen. Returns whether one
    /// runs.
    pub(super) fn look(&self) -> bool {
        let running = self.watch.as_ref().filter(|watch| !watch.has_failed());
        if let Some(watch) = running {
            watch.look();
        }
        running.is_some()
    }

    /// Ask the watch and the store to end, without waiting. A close that began
    /// no quit gets the last writes here; after a quit this asks for nothing new.
    pub(in crate::app::state) fn signal_stop(&self) {
        self.signal_store_stop(super::moment());
        self.watch.iter().chain(&self.writer).for_each(|watch| watch.signal_stop());
    }

    /// Wait for the watch until `deadline`, and let it go.
    pub(in crate::app::state) fn finish_by(&mut self, deadline: Instant) {
        for mut watch in self.watch.take().into_iter().chain(self.writer.take()) {
            watch.finish_by(deadline);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexboardSide, Watching, wanted_rules};
    use crate::app::standalone::AppRole;
    use crate::config::{Exclusion, HexboardSettings, Pause};
    use crate::platform::{Captures, GUARDIAN, HEXPICK, HEXSNAP, HEXSPAN, WatchRefused, WatchRules, WriteAnswer, WriteOrder};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Instant;

    type Calls = Rc<RefCell<Vec<String>>>;

    /// A watch that only notes what it is asked; it cannot listen when the
    /// second field is set.
    struct Noting(Calls, bool);

    impl Noting {
        fn note(&self, call: &str) {
            self.0.borrow_mut().push(call.to_owned());
        }
    }

    impl Watching for Noting {
        fn follow_rules(&self, rules: WatchRules) {
            self.note(match (rules.paused, rules.keep_images) {
                (true, _) => "rules paused",
                (false, true) => "rules with images",
                (false, false) => "rules without images",
            });
        }
        fn has_failed(&self) -> bool {
            self.1
        }
        fn let_go(self: Box<Self>) {
            self.note("let go");
        }
        fn look(&self) {
            self.note("look");
        }
        fn take_captures(&self) -> Captures {
            self.note("take");
            Captures::default()
        }
        fn write(&self, _order: WriteOrder) {
            self.note("write");
        }
        fn take_written(&self) -> Vec<WriteAnswer> {
            Vec::new()
        }
        fn signal_stop(&self) {
            self.note("signal");
        }
        fn finish_by(&mut self, _deadline: Instant) {
            self.note("finish");
        }
    }

    impl Drop for Noting {
        fn drop(&mut self) {
            self.note("dropped");
        }
    }

    fn recording() -> HexboardSettings {
        HexboardSettings { capture: true, ..HexboardSettings::default() }
    }

    fn follow(side: &mut HexboardSide, calls: &Calls, rules: Option<WatchRules>) {
        side.follow(rules, |_| {
            calls.borrow_mut().push("start".to_owned());
            Ok(Box::new(Noting(Rc::clone(calls), false)))
        });
    }

    fn taken(calls: &Calls) -> Vec<String> {
        std::mem::take(&mut calls.borrow_mut())
    }

    #[test]
    fn a_module_s_process_capture_off_a_pause_and_an_unread_pause_each_start_no_watch() {
        let on = Some(Pause::Off);
        assert!(wanted_rules(AppRole::Hexway, &recording(), &[], on, 0).is_some());
        for identity in [HEXPICK, HEXSNAP, HEXSPAN, GUARDIAN] {
            assert!(wanted_rules(AppRole::Module(identity), &recording(), &[], on, 0).is_none(), "{identity:?}");
        }
        let off = HexboardSettings::default();
        assert!(!off.capture, "off until turned on");
        for (settings, pause) in [(off, on), (recording(), None), (recording(), Some(Pause::On)), (recording(), Some(Pause::Until(5)))] {
            let rules = wanted_rules(AppRole::Hexway, &settings, &[], pause, 4);
            let calls = Calls::default();
            follow(&mut HexboardSide::default(), &calls, rules);
            assert!(taken(&calls).is_empty(), "{pause:?}");
        }
    }

    #[test]
    fn the_rules_are_the_file_s_kinds_item_limit_and_apps() {
        for kinds in [(true, false, false), (false, true, false), (false, false, true)] {
            let (keep_rich, keep_images, keep_files) = kinds;
            let settings = HexboardSettings { keep_rich, keep_images, keep_files, ..recording() };
            let rules = wanted_rules(AppRole::Hexway, &settings, &[], Some(Pause::Off), 0).expect("runs");
            assert_eq!((rules.keep_rich, rules.keep_images, rules.keep_files), kinds);
        }
        let settings = HexboardSettings { max_total_mb: 16, max_item_mb: 256, ..recording() };
        let vault = Exclusion { id: "a".to_owned(), process: "Vault.exe".to_owned(), name: None };
        let rules = wanted_rules(AppRole::Hexway, &settings, &[vault], Some(Pause::Off), 0).expect("runs");
        assert!(!rules.paused);
        assert_eq!(rules.most_item_bytes, 8 << 20, "half the total");
        assert_eq!(rules.excluded, ["Vault.exe"]);
    }

    #[test]
    fn one_watch_follows_the_rules_and_is_let_go_when_there_are_none() {
        let calls = Calls::default();
        let mut side = HexboardSide::default();
        let rules = |settings: HexboardSettings| wanted_rules(AppRole::Hexway, &settings, &[], Some(Pause::Off), 0);
        follow(&mut side, &calls, rules(recording()));
        follow(&mut side, &calls, rules(HexboardSettings { keep_images: false, ..recording() }));
        assert_eq!(taken(&calls), ["start", "rules without images"]);
        assert!(side.look());
        assert_eq!(taken(&calls), ["look"]);
        follow(&mut side, &calls, None);
        assert_eq!(taken(&calls), ["let go", "dropped"], "never waited for");
        assert!(!side.look() && taken(&calls).is_empty());
    }

    #[test]
    fn a_quit_tells_the_watch_then_waits_for_it_and_lets_it_go() {
        let calls = Calls::default();
        let mut side = HexboardSide::default();
        follow(&mut side, &calls, Some(WatchRules::default()));
        taken(&calls);
        side.signal_stop();
        side.finish_by(Instant::now());
        assert_eq!(taken(&calls), ["signal", "finish", "dropped"]);
    }

    #[test]
    fn a_writer_beside_no_watch_is_ended_with_the_quit_too() {
        let calls = Calls::default();
        let writer = || Some(Box::new(Noting(Rc::clone(&calls), false)) as Box<dyn Watching>);
        let mut side = HexboardSide { writer: writer(), ..HexboardSide::default() };
        side.end_watch_for_quit();
        side.signal_stop();
        side.finish_by(Instant::now());
        assert_eq!(taken(&calls), ["rules paused", "signal", "signal", "finish", "dropped"]);
    }

    #[test]
    fn once_a_quit_begins_the_watch_stops_and_nothing_restarts_it() {
        let calls = Calls::default();
        let mut side = HexboardSide::default();
        follow(&mut side, &calls, Some(WatchRules::default()));
        taken(&calls);
        side.end_watch_for_quit();
        assert_eq!(taken(&calls), ["rules paused", "signal"]);
        follow(&mut side, &calls, Some(WatchRules::default()));
        follow(&mut side, &calls, None);
        assert!(taken(&calls).is_empty(), "kept for the last wait");
        side.finish_by(Instant::now());
        follow(&mut side, &calls, Some(WatchRules::default()));
        assert_eq!(taken(&calls), ["finish", "dropped"], "no new watch");
    }

    #[test]
    fn a_watch_that_does_not_start_is_tried_again() {
        let calls = Calls::default();
        let mut side = HexboardSide::default();
        side.follow(Some(WatchRules::default()), |_| Err(WatchRefused::ThreadFailed));
        assert!(!side.look());
        side.follow(Some(WatchRules::default()), |_| Ok(Box::new(Noting(Rc::clone(&calls), true))));
        assert!(!side.look(), "one that cannot listen does not run");
        follow(&mut side, &calls, Some(WatchRules::default()));
        assert_eq!(taken(&calls), ["let go", "dropped", "start"]);
    }

    #[test]
    fn a_pause_the_file_does_not_hold_stays_when_it_is_the_stricter_and_a_read_one_is_replaced() {
        let mut side = HexboardSide::default();
        side.take_read_pause(Pause::On);
        side.take_read_pause(Pause::Off);
        assert_eq!(side.pause, Some(Pause::Off), "resumed by hand");
        side.hold_unsaved_pause(Pause::Until(10));
        for (read, holds) in [
            (Pause::Off, Pause::Until(10)),
            (Pause::Until(4), Pause::Until(10)),
            (Pause::Until(20), Pause::Until(20)),
            (Pause::On, Pause::On),
        ] {
            side.take_read_pause(read);
            assert_eq!(side.pause, Some(holds), "{read:?}");
        }
        side.hold_unsaved_pause(Pause::Off);
        side.take_read_pause(Pause::Until(4));
        assert_eq!(side.pause, Some(Pause::Until(4)));
    }

    #[test]
    fn a_timed_pause_ends_at_its_moment_and_an_open_one_never() {
        let mut side = HexboardSide { pause: Some(Pause::Until(10)), ..HexboardSide::default() };
        assert!(!side.end_pause(9));
        assert!(side.end_pause(10));
        assert_eq!(side.pause, Some(Pause::Off));
        side.pause = Some(Pause::On);
        assert!(!side.end_pause(u64::MAX));
    }
}
