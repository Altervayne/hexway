//! Replacing the Windows taskbar, on the UI side. The person turns it on in
//! Settings; Replace now has a guardian process watch Hexway, records how
//! Windows was, hides the taskbar on every screen and takes the tray, then
//! waits 15 s to be kept; only Keep writes the choice. Every take stands only
//! on the self-checks of what it asks of Explorer undocumented. While Hexway holds
//! it, the taskbar is hidden again whenever
//! Explorer shows it, until Explorer fights every hide for 10 s, and the
//! status net keeps the tray, quick settings, the clock and the bell on a
//! bar. Meanwhile Windows' auto-hide is Hexway's: a change to it is not
//! kept, and the setting recorded before the take is what comes back.
//! Turning it off, quitting, a close from outside, the session ending,
//! Reset all, a panic on any thread and a tray that stops give it back, each
//! through the one owner of the hold; the guardian, or else a start, puts
//! back a hold nobody gave back, and Hexway never hides it again by itself
//! after that. The app state is the hands the steps run on.

// Submodules.
mod setup_marks;
mod takeover_bands;
mod takeover_chip;
mod takeover_choices;
mod takeover_due;
mod takeover_flow;
mod takeover_guardian;
mod takeover_page;
mod takeover_record;
mod takeover_repair;
mod takeover_retry;
mod takeover_start;
mod takeover_touches;
mod takeover_watch;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::screens::NoticeWindow;
use crate::app::takeover::{
    BandCheck, BandFollow, GiveBackDue, HELD, Held, RecordWatchSide, RehideWatch, RestoreGuard, ShellHands, ShellTouch, StartRetry, TakeStage, TakeoverPhase, forced_failure, say_end_not_noted, unix_now,
};
use crate::config::{Hold, LastEnd, RecordWriteError, RestoreFile, SetAside};
use crate::platform::{
    TaskbarShowWatch, await_taskbar_hidden, hide_shown_taskbars, hide_windows_taskbars, pause_answering_sent, say_auto_hide_holders, set_taskbar_state,
    show_windows_taskbars, taskbar_state, trace_start, windows_taskbar_hidden,
};

/// What the UI thread keeps of the takeover.
pub(super) struct TakeoverSide {
    pub(super) phase: TakeoverPhase,
    /// The switch was turned on and the flow shows, nothing changed yet.
    pub(super) flow_open: bool,
    /// This installation and Windows' build, read at start.
    pub(super) installation: Option<String>,
    pub(super) build: Option<u32>,
    /// The restore record, when `%LOCALAPPDATA%` gives it a place.
    pub(super) record: Option<RestoreFile>,
    /// The watch of the record's folder, while a hold stands.
    record_watch: RecordWatchSide,
    /// The hold in place, while Hexway holds the taskbar.
    pub(super) hold: Option<Hold>,
    /// Hearing Explorer show its taskbar while it is hidden.
    pub(super) watch: Option<TaskbarShowWatch>,
    /// The Explorer process whose taskbar the take or the last restart hid:
    /// the only one whose windows a look hides by level.
    pub(super) explorer: Option<u32>,
    pub(super) rehide: RehideWatch,
    /// When the bars last re-docked after Explorer's taskbar changed, and
    /// how their bands settle after it.
    pub(super) redocked_at: Option<Duration>,
    pub(super) band: BandFollow,
    /// The looks at the bands after the taskbar's last change.
    pub(super) band_check: BandCheck,
    /// The repair of a bar pushed off its edge.
    repair: takeover_repair::BandRepair,
    /// The trial's chip on the main bar.
    pub(super) chip: Option<NoticeWindow>,
    /// The Windows key switch whose last write `state.ini` refused: its row
    /// says so until a write lands or the window closes.
    pub(super) keys_refused: Option<crate::app::takeover::KeySwitch>,
    /// The last hold ended without Hexway giving the taskbar back.
    pub(super) unclean: bool,
    /// A give-back whose record may still stand.
    give_back_due: Option<GiveBackDue>,
    /// The tries of the take Hexway's start makes.
    start_retry: StartRetry,
    /// The busy marks the host carries for a setup, as last put there.
    pub(super) marked_busy: u32,
    /// The record is being settled, which reads the taskbar's state too.
    pub(super) settling: bool,
    /// The guardian process that watches the hold.
    guardian: takeover_guardian::GuardianSide,
    /// The self-checks of Explorer's touches.
    touches: takeover_touches::TouchSide,
    /// The clock the trial and the re-hide budget count on.
    origin: Instant,
    /// Gives the taskbar back if nothing did before the state drops.
    _guard: RestoreGuard,
}

impl Default for TakeoverSide {
    fn default() -> TakeoverSide {
        TakeoverSide {
            phase: TakeoverPhase::Beside,
            flow_open: false,
            installation: None,
            build: None,
            record: None,
            record_watch: RecordWatchSide::default(),
            hold: None,
            watch: None,
            explorer: None,
            rehide: RehideWatch::default(),
            redocked_at: None,
            band: BandFollow::default(),
            band_check: BandCheck::default(),
            repair: takeover_repair::BandRepair::default(),
            chip: None,
            keys_refused: None,
            unclean: false,
            give_back_due: None,
            start_retry: StartRetry::default(),
            marked_busy: 0,
            settling: false,
            guardian: takeover_guardian::GuardianSide::default(),
            touches: takeover_touches::TouchSide::default(),
            origin: Instant::now(),
            _guard: RestoreGuard,
        }
    }
}

impl TakeoverSide {
    /// Now, on the takeover's clock.
    pub(super) fn clock(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// Whether a read of the taskbar's state is the take's own: not a settle's,
/// not the give-back's or the rehide's once a hold is in place.
fn is_take_read(settling: bool, phase_holds: bool, hold_noted: bool) -> bool {
    !settling && !phase_holds && !hold_noted
}

impl ShellHands for AppState {
    /// Only the take's own read is traced.
    fn taskbar_state(&mut self) -> Option<u32> {
        let state = taskbar_state();
        let take_read = is_take_read(self.takeover.settling, self.takeover.phase.holds(), HELD.holds());
        if let Some(bits) = state.filter(|_| take_read) {
            trace_start("state read", || format!("(auto-hide bits {bits})"));
        }
        state
    }

    fn set_taskbar_state(&mut self, bits: u32) {
        set_taskbar_state(bits);
    }

    fn await_release(&mut self) {
        self.wait_for_strips();
    }

    /// Traced while a take hides the taskbar, not when the rehide does; a
    /// take that hid it says who holds each edge's auto-hide slot now.
    fn hide_taskbars(&mut self) -> bool {
        let hidden = hide_windows_taskbars();
        if hidden && !self.takeover.phase.holds() {
            trace_start("hidden", String::new);
            say_auto_hide_holders();
            trace_start("holders under the take read", String::new);
        }
        hidden
    }

    fn await_hidden(&mut self) -> bool {
        let hidden = await_taskbar_hidden();
        trace_start("hidden checked", String::new);
        hidden
    }

    fn show_taskbars(&mut self) {
        show_windows_taskbars();
    }

    fn hide_shown_taskbars(&mut self, explorer: u32, by: &'static str) -> usize {
        hide_shown_taskbars(explorer, by)
    }

    fn watch_shows(&mut self) {
        self.watch_taskbar();
    }

    fn stop_watching_shows(&mut self) {
        self.takeover.watch = None;
    }

    fn taskbar_hidden(&mut self) -> bool {
        windows_taskbar_hidden()
    }

    fn settle_bands(&mut self) {
        self.renegotiate_bands();
        trace_start("bands settled", String::new);
    }

    fn take_tray(&mut self) -> bool {
        trace_start("tray requested", String::new);
        self.tray.replaces_taskbar = true;
        self.follow_tray_role();
        let held = self.tray.role.holds();
        if held {
            trace_start("take done", String::new);
        }
        held
    }

    fn give_back_tray(&mut self) {
        self.tray.replaces_taskbar = false;
        self.follow_tray_role();
    }

    fn start_guardian(&mut self) -> bool {
        self.guard_take()
    }

    /// The hold is the restore guard's from the moment it is recorded, so a
    /// panic halfway through a take still gives the taskbar back.
    fn write_hold(&mut self, hold: &Hold) -> bool {
        let poster = self.host.handle().worker_poster();
        let side = &mut self.takeover;
        let (Some(record), Some(installation)) = (side.record.as_mut(), side.installation.as_deref()) else {
            return false;
        };
        if record.write_hold(installation, hold).is_err() {
            return false;
        }
        HELD.wake_through(poster);
        HELD.note(Held { hold: *hold, record: record.path().to_path_buf(), installation: installation.to_owned() });
        trace_start("hold recorded", String::new);
        true
    }

    fn note_end(&mut self, end: LastEnd) {
        let side = &mut self.takeover;
        if let (Some(record), Some(installation)) = (side.record.as_mut(), side.installation.as_deref()) {
            say_end_not_noted(record.write_intended_end(installation, end));
        }
    }

    fn write_release(&mut self, end: LastEnd) -> bool {
        let side = &mut self.takeover;
        let (Some(record), Some(installation)) = (side.record.as_mut(), side.installation.as_deref()) else {
            return false;
        };
        for _ in 0..2 {
            match record.write_release(installation, end, unix_now()) {
                Ok(()) => return true,
                Err(RecordWriteError::ChangedOnDisk) => {
                    record.read(installation);
                }
                Err(RecordWriteError::Failed(error)) => {
                    eprintln!("hexway: the note about Windows' taskbar could not be written: {error}");
                    return false;
                }
            }
        }
        false
    }

    fn set_record_aside(&mut self, kind: SetAside) {
        if let Some(record) = self.takeover.record.as_mut() {
            if let Err(error) = record.set_aside(kind, unix_now()) {
                eprintln!("hexway: the note about Windows' taskbar could not be set aside: {error}");
            }
        }
    }

    fn pause(&mut self, wait: Duration) {
        pause_answering_sent(wait);
    }

    fn check_touches(&mut self, stage: TakeStage) -> Result<(), ShellTouch> {
        self.check_take_touches(stage)
    }

    fn forced_failure(&mut self) -> Option<ShellTouch> {
        forced_failure()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::is_take_read;

    #[test]
    fn only_the_reads_a_take_makes_itself_are_the_takes() {
        assert!(is_take_read(false, false, false));
        // A settle reads the state too, before the take and again inside it.
        assert!(!is_take_read(true, false, false));
        // The give-back, the rehide and a refused take's give-back read it while a hold stands.
        assert!(!is_take_read(false, true, false));
        assert!(!is_take_read(false, false, true));
        assert!(!is_take_read(false, true, true));
    }
}
