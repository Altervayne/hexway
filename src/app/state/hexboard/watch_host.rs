//! The clipboard watch as Hexway hosts it: it runs only while Hexboard's file
//! says to record and recording is not paused, never in a module's own
//! program, and follows the file's rules while it runs. Nothing is kept of
//! what it captures.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::app::standalone::AppRole;
use crate::config::{Exclusion, HexboardSettings, Pause};
use crate::platform::{ClipboardWatch, WatchOrder, WatchRefused, WatchRules};

/// A running watch, as the host drives it.
pub(super) trait Watching {
    fn follow_rules(&self, rules: WatchRules);
    /// Whether it found it cannot listen.
    fn has_failed(&self) -> bool;
    /// End it without waiting; nothing of it is delivered after.
    fn let_go(self: Box<Self>);
    /// Read the clipboard if it changed since the watch last looked.
    fn look(&self);
    /// Take the captures waiting and drop them.
    fn drain(&self);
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

    fn drain(&self) {
        drop(self.take_captures());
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
    watch: Option<Box<dyn Watching>>,
    /// `None` until read, and nothing is watched before.
    pub(super) pause: Option<Pause>,
    /// A quit began: the watch is ending and no other starts.
    quitting: bool,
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

    fn release(&mut self) {
        if let Some(watch) = self.watch.take() {
            watch.let_go();
        }
    }

    /// A quit began: the watch stops reading, what waits is dropped, and it
    /// is kept for `finish_by`.
    pub(in crate::app::state) fn end_for_quit(&mut self) {
        self.quitting = true;
        if let Some(watch) = &self.watch {
            watch.follow_rules(WatchRules { paused: true, ..WatchRules::default() });
            watch.signal_stop();
        }
    }

    /// A timed pause ran out by `now`. Returns whether one did.
    pub(super) fn end_pause(&mut self, now: u64) -> bool {
        let ran_out = matches!(self.pause, Some(pause @ Pause::Until(_)) if !pauses(pause, now));
        if ran_out {
            self.pause = Some(Pause::Off);
        }
        ran_out
    }

    pub(super) fn drain(&self) {
        if let Some(watch) = &self.watch {
            watch.drain();
        }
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

    /// Ask the watch to end, without waiting.
    pub(in crate::app::state) fn signal_stop(&self) {
        if let Some(watch) = &self.watch {
            watch.signal_stop();
        }
    }

    /// Wait for the watch until `deadline`, and let it go.
    pub(in crate::app::state) fn finish_by(&mut self, deadline: Instant) {
        if let Some(mut watch) = self.watch.take() {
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
    use crate::platform::{GUARDIAN, HEXPICK, HEXSNAP, HEXSPAN, WatchRefused, WatchRules};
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
        fn drain(&self) {
            self.note("drain");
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
        side.drain();
        assert!(side.look());
        assert_eq!(taken(&calls), ["drain", "look"]);
        follow(&mut side, &calls, None);
        assert_eq!(taken(&calls), ["let go", "dropped"], "never waited for");
        side.drain();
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
    fn once_a_quit_begins_the_watch_stops_and_nothing_restarts_it() {
        let calls = Calls::default();
        let mut side = HexboardSide::default();
        follow(&mut side, &calls, Some(WatchRules::default()));
        taken(&calls);
        side.end_for_quit();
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
    fn a_timed_pause_ends_at_its_moment_and_an_open_one_never() {
        let mut side = HexboardSide { pause: Some(Pause::Until(10)), ..HexboardSide::default() };
        assert!(!side.end_pause(9));
        assert!(side.end_pause(10));
        assert_eq!(side.pause, Some(Pause::Off));
        side.pause = Some(Pause::On);
        assert!(!side.end_pause(u64::MAX));
    }
}
