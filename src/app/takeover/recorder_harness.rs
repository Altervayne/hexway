//! The hands the takeover's tests take and give back with: they record each
//! step, answer as told, and keep a restore record on disk when given one.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::restore_guard::HeldSlot;
use super::touch_check::{ShellTouch, TakeStage};
use super::way_back::ShellHands;
use crate::config::{Hold, LastEnd, RecordRead, RestoreFile, SetAside};

/// The installation the record on disk is of.
pub(in crate::app) const HERE: &str = "5d1f0c8a93b7e214";

/// Hands that record each step and answer as told.
pub(in crate::app) struct Recorder {
    pub(in crate::app) steps: Vec<String>,
    /// The taskbar's state as Windows reads it.
    pub(in crate::app) state: Option<u32>,
    /// Reads unanswered at first, and those answered after them, before none is.
    pub(in crate::app) unanswered_reads: usize,
    pub(in crate::app) answered_reads: usize,
    /// Sets that do not land before this many have been made.
    pub(in crate::app) sets_ignored: usize,
    pub(in crate::app) record_writes: bool,
    pub(in crate::app) taskbars: bool,
    pub(in crate::app) hidden: bool,
    /// Explorer shows its main taskbar window again at once after a hide.
    pub(in crate::app) shows_again: bool,
    pub(in crate::app) tray_takes: bool,
    /// A guardian starts and watches.
    pub(in crate::app) guardian: bool,
    /// Settling the bands makes Explorer show a secondary screen's taskbar.
    pub(in crate::app) bands_show_secondary: bool,
    pub(in crate::app) secondary_shown: bool,
    pub(in crate::app) watching: bool,
    /// The Explorer process the taskbar's windows belong to.
    pub(in crate::app) explorer: u32,
    /// Whether `slot` held a hold at each show, when one is watched.
    pub(in crate::app) slot: Option<&'static HeldSlot>,
    pub(in crate::app) held_at_show: Vec<bool>,
    /// The check that fails, at its stage, and the touch a debug build forces.
    pub(in crate::app) touch_fails: Option<(TakeStage, ShellTouch)>,
    pub(in crate::app) forced: Option<ShellTouch>,
    /// The record on disk each write also goes to, when there is one.
    pub(in crate::app) file: Option<RestoreFile>,
}

impl Default for Recorder {
    fn default() -> Recorder {
        Recorder {
            steps: Vec::new(),
            state: Some(2),
            unanswered_reads: 0,
            answered_reads: usize::MAX,
            sets_ignored: 0,
            record_writes: true,
            taskbars: true,
            hidden: false,
            shows_again: false,
            tray_takes: true,
            guardian: true,
            bands_show_secondary: false,
            secondary_shown: false,
            watching: false,
            explorer: 1,
            slot: None,
            held_at_show: Vec::new(),
            touch_fails: None,
            forced: None,
            file: None,
        }
    }
}

impl Recorder {
    /// What the record on disk says; none without one.
    pub(in crate::app) fn read_record(&mut self) -> RecordRead {
        self.file.as_mut().map_or(RecordRead::Absent, |file| file.read(HERE))
    }
}

impl ShellHands for Recorder {
    fn taskbar_state(&mut self) -> Option<u32> {
        self.steps.push("read".to_owned());
        if self.unanswered_reads > 0 {
            self.unanswered_reads -= 1;
            return None;
        }
        self.answered_reads = self.answered_reads.checked_sub(1)?;
        self.state
    }
    fn set_taskbar_state(&mut self, bits: u32) {
        self.steps.push(format!("set {bits}"));
        if self.sets_ignored > 0 {
            self.sets_ignored -= 1;
        } else {
            self.state = Some(bits);
        }
    }
    fn await_release(&mut self) {
        self.steps.push("await".to_owned());
    }
    fn hide_taskbars(&mut self) -> bool {
        self.steps.push("hide".to_owned());
        self.hidden = self.taskbars;
        self.secondary_shown &= !self.taskbars;
        self.taskbars
    }
    fn await_hidden(&mut self) -> bool {
        self.steps.push("await hidden".to_owned());
        self.hidden &= !self.shows_again;
        self.hidden
    }
    fn show_taskbars(&mut self) {
        self.steps.push("show".to_owned());
        self.hidden = false;
        self.secondary_shown = self.taskbars;
        self.held_at_show.extend(self.slot.map(HeldSlot::holds));
    }
    fn hide_shown_taskbars(&mut self, explorer: u32, by: &'static str) -> usize {
        if explorer != self.explorer {
            self.steps.push(format!("hide shown 0 by {by}"));
            return 0;
        }
        let shown = usize::from(self.taskbars && !self.hidden) + usize::from(self.secondary_shown);
        self.steps.push(format!("hide shown {shown} by {by}"));
        self.hidden = self.taskbars;
        self.secondary_shown = false;
        shown
    }
    fn watch_shows(&mut self) {
        self.steps.push("watch".to_owned());
        self.watching = true;
    }
    fn stop_watching_shows(&mut self) {
        self.steps.push("unwatch".to_owned());
        self.watching = false;
    }
    fn taskbar_hidden(&mut self) -> bool {
        self.hidden
    }
    fn settle_bands(&mut self) {
        self.steps.push("bands".to_owned());
        self.secondary_shown |= self.bands_show_secondary;
    }
    fn take_tray(&mut self) -> bool {
        self.steps.push("take tray".to_owned());
        self.tray_takes
    }
    fn give_back_tray(&mut self) {
        self.steps.push("tray".to_owned());
    }
    fn start_guardian(&mut self) -> bool {
        self.steps.push("guardian".to_owned());
        self.guardian
    }
    fn write_hold(&mut self, hold: &Hold) -> bool {
        self.steps.push(format!("hold {} {}", hold.before, hold.applied));
        self.record_writes && self.file.as_mut().is_none_or(|file| file.write_hold(HERE, hold).is_ok())
    }
    fn note_end(&mut self, end: LastEnd) {
        self.steps.push(format!("ended {end:?}"));
        if let Some(file) = self.file.as_mut() {
            file.write_intended_end(HERE, end).expect("the record on disk takes it");
        }
    }
    fn write_release(&mut self, end: LastEnd) -> bool {
        self.steps.push(format!("release {end:?}"));
        self.record_writes && self.file.as_mut().is_none_or(|file| file.write_release(HERE, end, 0).is_ok())
    }
    fn set_record_aside(&mut self, kind: SetAside) {
        self.steps.push(format!("aside {kind:?}"));
    }
    fn pause(&mut self, wait: Duration) {
        self.steps.push(format!("pause {}", wait.as_secs()));
    }
    fn check_touches(&mut self, stage: TakeStage) -> Result<(), ShellTouch> {
        self.touch_fails.filter(|(at, _)| *at == stage).map_or(Ok(()), |(_, touch)| Err(touch))
    }
    fn forced_failure(&mut self) -> Option<ShellTouch> {
        self.forced
    }
}

pub(in crate::app) fn steps(hands: &Recorder) -> Vec<&str> {
    hands.steps.iter().map(String::as_str).collect()
}

