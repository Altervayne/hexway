//! Replacing the Windows taskbar, on the UI side. The person turns it on in
//! Settings; Replace now records how Windows was, hides the taskbar on every
//! screen and takes the tray, then waits 15 s to be kept; only Keep writes
//! the choice. While Hexway holds it, the taskbar is hidden again whenever
//! Explorer shows it, until Explorer fights every hide for 10 s, and the
//! status net keeps the tray, quick settings, the clock and the bell on a
//! bar. Meanwhile Windows' auto-hide is Hexway's: a change to it is not
//! kept, and the setting recorded before the take is what comes back.
//! Turning it off, quitting, a close from outside, the session ending,
//! Reset all, a panic on any thread and a tray that stops give it back, each
//! through the one owner of the hold; a start puts back a hold nobody gave
//! back and never hides it again by itself after that. The app state is the
//! hands the steps run on.

// Submodules.
mod takeover_bands;
mod takeover_chip;
mod takeover_choices;
mod takeover_flow;
mod takeover_start;
mod takeover_watch;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::screens::NoticeWindow;
use crate::app::takeover::{BandCheck, BandFollow, HELD, Held, RehideWatch, RestoreGuard, ShellHands, TakeoverPhase, unix_now};
use crate::config::{Hold, LastEnd, RecordWriteError, RestoreFile, SetAside, ShellWinKeys, WinKeyOwner};
use crate::platform::{
    TaskbarShowWatch, hide_windows_taskbars, set_taskbar_state, show_windows_taskbars, taskbar_state,
    windows_taskbar_hidden,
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
    /// The hold in place, while Hexway holds the taskbar.
    pub(super) hold: Option<Hold>,
    /// Hearing Explorer show its taskbar while it is hidden.
    pub(super) watch: Option<TaskbarShowWatch>,
    pub(super) rehide: RehideWatch,
    /// When the bars last re-docked after Explorer's taskbar changed, and
    /// how their bands settle after it.
    pub(super) redocked_at: Option<Duration>,
    pub(super) band: BandFollow,
    /// The looks at the bands after the taskbar's last change.
    pub(super) band_check: BandCheck,
    /// The trial's chip on the main bar.
    pub(super) chip: Option<NoticeWindow>,
    /// The keyboard choices the flow took, written on Keep: the shortcuts
    /// follow Hexway's bar unless the person says otherwise; the Windows key
    /// alone stays Windows' unless chosen.
    pub(super) flow_win_keys: ShellWinKeys,
    /// The last hold ended without Hexway giving the taskbar back.
    pub(super) unclean: bool,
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
            hold: None,
            watch: None,
            rehide: RehideWatch::default(),
            redocked_at: None,
            band: BandFollow::default(),
            band_check: BandCheck::default(),
            chip: None,
            flow_win_keys: ShellWinKeys {
                win_key: WinKeyOwner::Windows,
                shortcuts: WinKeyOwner::Hexway,
            },
            unclean: false,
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

impl ShellHands for AppState {
    fn taskbar_state(&mut self) -> Option<u32> {
        taskbar_state()
    }

    fn set_taskbar_state(&mut self, bits: u32) {
        set_taskbar_state(bits);
    }

    fn hide_taskbars(&mut self) -> bool {
        hide_windows_taskbars()
    }

    fn show_taskbars(&mut self) {
        show_windows_taskbars();
    }

    fn taskbar_hidden(&mut self) -> bool {
        windows_taskbar_hidden()
    }

    fn settle_bands(&mut self) {
        self.renegotiate_bands();
    }

    fn take_tray(&mut self) -> bool {
        self.tray.replaces_taskbar = true;
        self.follow_tray_role();
        self.tray.role.holds()
    }

    fn give_back_tray(&mut self) {
        self.tray.replaces_taskbar = false;
        self.follow_tray_role();
    }

    /// The hold is the restore guard's from the moment it is recorded, so a
    /// panic halfway through a take still gives the taskbar back.
    fn write_hold(&mut self, hold: &Hold) -> bool {
        let side = &mut self.takeover;
        let (Some(record), Some(installation)) = (side.record.as_mut(), side.installation.as_deref()) else {
            return false;
        };
        if record.write_hold(installation, hold).is_err() {
            return false;
        }
        HELD.note(Held { hold: *hold, record: record.path().to_path_buf(), installation: installation.to_owned() });
        true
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
        std::thread::sleep(wait);
    }
}
