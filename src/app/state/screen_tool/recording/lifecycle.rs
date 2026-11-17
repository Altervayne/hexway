//! What stops a recording from outside it, its file kept: the session locked
//! or switched away from, the machine going to sleep, and the recorded
//! screen gone, resized, moved or rescaled. A screen that only moved on the
//! desktop stops it too: the recorder holds its screen by its bounds, so it
//! would stop on its own. A countdown under way is cancelled instead,
//! recording nothing. While the person is away (locked, or asleep) the chip
//! a recording's end owes is held, and shows once they are back; a wake or
//! an unlock reads whether the session is locked now, so an event heard out
//! of order never holds a chip forever. The red dot on the Snip item and on
//! the bars, and the busy mark a setup reads, follow the recording here.

// -- Std Imports --
use std::path::PathBuf;
use std::time::Instant;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::ScreenTool;
use super::recovery_worker::RecoveryRun;
use crate::platform::{Monitor, ScreenRectangle, SessionWatch, SystemEvent, enumerate_monitors, session_locked};
use crate::screen_tools::RecordStage;
use crate::ui::{RecordEnd, SavedAfter};

/// A recording's end, said once the person is back: the line, the file it is
/// about, and the screen its chip shows by.
type HeldEnd = (RecordEnd, Option<PathBuf>, ScreenRectangle);

/// How many times the session's lock is registered for, at most.
const WATCH_TRIES: u8 = 2;

/// What a recording's life hangs on beside it.
#[derive(Default)]
pub(in crate::app::state::screen_tool) struct Lifecycle {
    /// The session is locked or switched away from.
    locked: bool,
    /// The machine went to sleep and has not woken yet.
    asleep: bool,
    /// The last end said while the person was away.
    held: Option<HeldEnd>,
    /// When a quit was asked while a recording finished its file.
    pub(super) exit_asked: Option<Instant>,
    /// When Setup or the uninstaller first asked the quit, which then ends
    /// by their limit.
    pub(super) setup_asked: Option<Instant>,
    /// The host's registration for the session's lock, and the tries so far.
    session_watch: Option<SessionWatch>,
    watch_tries: u8,
    /// The worker saving what a crash cut short, until it answers.
    pub(super) recovery: Option<RecoveryRun>,
}

/// How the session or the machine changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LifeEvent {
    Locked,
    Unlocked,
    Asleep,
    Awake,
}

/// The change a system event names, if it is one.
pub(super) fn life_event(event: SystemEvent) -> Option<LifeEvent> {
    match event {
        SystemEvent::SessionLocked => Some(LifeEvent::Locked),
        SystemEvent::SessionUnlocked => Some(LifeEvent::Unlocked),
        SystemEvent::Suspending => Some(LifeEvent::Asleep),
        SystemEvent::Resumed => Some(LifeEvent::Awake),
        _ => None,
    }
}

impl Lifecycle {
    fn away(&self) -> bool {
        self.locked || self.asleep
    }

    /// Fold `event` in, `locked_now` being whether Windows says the session
    /// is locked now, when it can say. An unlock also means awake; a wake
    /// takes the session's own state.
    pub(super) fn follow(&mut self, event: LifeEvent, locked_now: Option<bool>) {
        match event {
            LifeEvent::Locked => self.locked = true,
            LifeEvent::Asleep => self.asleep = true,
            LifeEvent::Unlocked => (self.locked, self.asleep) = (locked_now.unwrap_or(false), false),
            LifeEvent::Awake => (self.locked, self.asleep) = (locked_now.unwrap_or(self.locked), false),
        }
    }

    /// `end` when it is said now; while the person is away it is held
    /// instead, a later one replacing it.
    pub(super) fn said_now(&mut self, end: HeldEnd) -> Option<HeldEnd> {
        if !self.away() {
            return Some(end);
        }
        self.held = Some(end);
        None
    }

    /// The end held while the person was away, once they are back.
    pub(super) fn back(&mut self) -> Option<HeldEnd> {
        if self.away() { None } else { self.held.take() }
    }
}

/// Whether the red dot shows, with the stage of the recording shown: its
/// recorder runs, past the countdown and not yet ending.
pub(super) fn dot_shows(stage: Option<RecordStage>) -> bool {
    matches!(stage, Some(RecordStage::Starting | RecordStage::Recording | RecordStage::Paused))
}

/// Whether a quit would end a recording now, with the stage of the one
/// shown and the recorders finishing alone: a countdown records nothing.
pub(super) fn owes_a_file(stage: Option<RecordStage>, finishing: usize) -> bool {
    stage.is_some_and(|stage| !matches!(stage, RecordStage::Countdown(_))) || finishing > 0
}

impl ScreenTool {
    /// Whether the Snip item and the bars show the red dot: its recorder
    /// runs, and its click stops it.
    pub(in crate::app::state) fn shows_dot(&self) -> bool {
        dot_shows(self.recording.as_ref().map(|recording| recording.run.flow.stage()))
    }

    /// Whether a quit would end a recording now: one under way, or a file
    /// still finishing.
    pub(in crate::app::state) fn records(&self) -> bool {
        owes_a_file(self.recording.as_ref().map(|recording| recording.run.flow.stage()), self.finishing.len())
    }

    /// Whether Hexway is quitting once a recording's file finished.
    pub(in crate::app::state) fn quitting(&self) -> bool {
        self.lifecycle.exit_asked.is_some()
    }
}

/// Whether the recorded `screen` at `dpi` is still on the desktop as it
/// was: same place, same size, same scale.
pub(super) fn screen_unchanged(screen: ScreenRectangle, dpi: u32, monitors: &[Monitor]) -> bool {
    monitors.iter().any(|monitor| monitor.bounds == screen && monitor.dpi == dpi)
}

impl AppState {
    /// Hear the session's lock on the host: as the app starts, and once more
    /// after a refusal, at the next change of screens or recording.
    pub(in crate::app::state) fn watch_session(&mut self) {
        let life = &mut self.screen_tool.lifecycle;
        if life.session_watch.is_some() || life.watch_tries >= WATCH_TRIES {
            return;
        }
        life.watch_tries += 1;
        life.session_watch = SessionWatch::register(self.host.handle());
        if life.session_watch.is_none() {
            eprintln!("hexway: the session's lock is not heard, so a recording does not stop for it");
        }
    }

    /// The session or the machine changed as `event` says: a lock or a sleep
    /// stops a recording, keeping its file; a wake or an unlock says an end
    /// held meanwhile, unless the session is still locked.
    pub(in crate::app::state) fn on_life_event(&mut self, event: SystemEvent) {
        let Some(event) = life_event(event) else {
            return;
        };
        let back = matches!(event, LifeEvent::Unlocked | LifeEvent::Awake);
        self.screen_tool.lifecycle.follow(event, if back { session_locked() } else { None });
        match back {
            true => self.say_held_recording_end(),
            false => self.stop_recording_for(SavedAfter::Asked),
        }
    }

    /// The displays changed: a recording whose screen is gone, or no longer
    /// has its place, size or scale, stops and keeps its file.
    pub(in crate::app::state::screen_tool) fn check_recorded_screen(&mut self) {
        self.watch_session();
        let Some((screen, dpi)) = self.screen_tool.recording.as_ref().map(|recording| (recording.run.screen, recording.dpi)) else {
            return;
        };
        // Screens that cannot be read stop nothing: the recorder still
        // stops on its own for a screen it lost.
        let Ok(monitors) = enumerate_monitors() else {
            return;
        };
        if !screen_unchanged(screen, dpi, &monitors) {
            self.stop_recording_for(SavedAfter::ScreensChanged);
        }
    }

    /// Stop the recording for `reason`, though the person did not ask.
    pub(in crate::app::state::screen_tool) fn stop_recording_for(&mut self, reason: SavedAfter) {
        let news = self.screen_tool.recording.as_mut().map(|recording| recording.run.stop_for(reason, Instant::now()));
        news.into_iter().for_each(|news| self.record_news(news));
    }

    /// Note a recording's `end` in the history, then say it on the chip by
    /// `screen`, about the file at `path`. The note comes first, so neither
    /// a quit nor the person being away loses it.
    pub(super) fn say_recording_end(&mut self, end: RecordEnd, path: Option<PathBuf>, screen: ScreenRectangle) {
        self.note_recording_end(&end, path.as_deref());
        self.say_or_hold_recording_end(end, path, screen);
    }

    /// Say a recording's end, already noted: while the person is away it
    /// waits for them, and while Hexway quits it is not said.
    pub(super) fn say_or_hold_recording_end(&mut self, end: RecordEnd, path: Option<PathBuf>, screen: ScreenRectangle) {
        if self.screen_tool.quitting() {
            return;
        }
        if let Some((end, path, screen)) = self.screen_tool.lifecycle.said_now((end, path, screen)) {
            self.say_record_end(end, screen);
            self.screen_tool.snap_chip.video = path;
        }
    }

    /// Say the end held while the person was away, once they are back; it
    /// was noted when it came.
    fn say_held_recording_end(&mut self) {
        if let Some((end, path, screen)) = self.screen_tool.lifecycle.back() {
            self.say_or_hold_recording_end(end, path, screen);
        }
    }

    /// Show the red dot on the Snip item and on every bar while the
    /// recorder runs, and put the recording on the host for a setup.
    pub(super) fn sync_recording_marks(&mut self) {
        let dot = self.screen_tool.shows_dot();
        if self.start.start.set_recording(dot) && self.start.visible {
            self.start.handle.invalidate_all();
        }
        self.follow_recording_on_bars();
        if !self.role.is_module() {
            self.mark_busy_for_setup();
        }
    }

    /// Hand every bar whether the red dot shows, repainting the ones that
    /// changed; a tip over a dot that went is taken down.
    pub(in crate::app::state) fn follow_recording_on_bars(&mut self) {
        let dot = self.screen_tool.shows_dot();
        let mut changed = false;
        for bar in &mut self.bars {
            if bar.bar.set_recording(dot) {
                bar.handle.invalidate_all();
                changed = true;
            }
        }
        if changed {
            self.refresh_hover_card();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{owes_a_file, screen_unchanged};
    use crate::platform::{Monitor, ScreenRectangle};
    use crate::screen_tools::{RecordFlow, RecordStage, Tracks};
    use std::time::Instant;

    const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn monitor(bounds: ScreenRectangle, dpi: u32) -> Monitor {
        Monitor { device_name: String::new(), bounds, work_area: bounds, is_primary: true, dpi }
    }

    #[test]
    fn the_recorded_screen_unplugged_resized_moved_or_rescaled_is_changed_and_another_screen_is_not() {
        let other = ScreenRectangle { left: 1920, top: 0, right: 3840, bottom: 1080 };
        assert!(screen_unchanged(SCREEN, 96, &[monitor(SCREEN, 96), monitor(other, 144)]), "a screen plugged beside it");
        assert!(!screen_unchanged(SCREEN, 96, &[monitor(other, 96)]), "unplugged");
        assert!(!screen_unchanged(SCREEN, 96, &[monitor(SCREEN, 144)]), "rescaled");
        let smaller = ScreenRectangle { right: 1280, bottom: 720, ..SCREEN };
        assert!(!screen_unchanged(SCREEN, 96, &[monitor(smaller, 96)]), "resized");
        let moved = ScreenRectangle { left: -1920, right: 0, ..SCREEN };
        assert!(!screen_unchanged(SCREEN, 96, &[monitor(moved, 96)]), "moved on the desktop: the recorder stops for it too");
        assert!(!screen_unchanged(SCREEN, 96, &[]), "no screen read");
    }

    #[test]
    fn the_busy_bit_is_clear_during_a_countdown_and_set_once_the_recorder_runs_or_a_file_finishes() {
        let countdown = RecordFlow::new(3, Tracks::default(), Instant::now()).stage();
        assert!(matches!(countdown, RecordStage::Countdown(_)));
        assert!(!owes_a_file(Some(countdown), 0), "a countdown records nothing");
        assert!(!owes_a_file(None, 0));
        for stage in [RecordStage::Starting, RecordStage::Recording, RecordStage::Paused, RecordStage::Ending] {
            assert!(owes_a_file(Some(stage), 0), "{stage:?}");
        }
        assert!(owes_a_file(None, 1), "a file finishing alone");
        assert!(owes_a_file(Some(countdown), 1));
    }
}
