//! The take and every way back, on hands that only record: the record is
//! written before any Windows setting changes, a take that cannot record
//! changes nothing, the bands settle once the taskbar is hidden and before
//! Hexway's tray is first, a give-back shows the taskbar
//! first, lets the tray go, and puts auto-hide back last, checked and tried
//! once more, and only a checked give-back records the release, with the end
//! each way back names. A record nobody gave back is settled the same way.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::recovery::{Settled, settle};
use super::restore_guard::HeldSlot;
use super::touch_check::{ShellTouch, TakeStage};
use super::way_back::{AUTO_HIDE, ShellHands, TakeRefusal, WayBack, give_back, original_of, take_over};
use crate::config::{Hold, LastEnd, RecordRead, RestoreRecord, SetAside};

/// Hands that record each step and answer as told.
pub(super) struct Recorder {
    pub(super) steps: Vec<String>,
    /// The taskbar's state as Windows reads it.
    pub(super) state: Option<u32>,
    /// Sets that do not land before this many have been made.
    pub(super) sets_ignored: usize,
    pub(super) record_writes: bool,
    pub(super) taskbars: bool,
    pub(super) hidden: bool,
    /// Explorer shows its main taskbar window again at once after a hide.
    pub(super) shows_again: bool,
    pub(super) tray_takes: bool,
    /// A guardian starts and watches.
    pub(super) guardian: bool,
    /// Settling the bands makes Explorer show a secondary screen's taskbar.
    pub(super) bands_show_secondary: bool,
    pub(super) secondary_shown: bool,
    pub(super) watching: bool,
    /// The Explorer process the taskbar's windows belong to.
    pub(super) explorer: u32,
    /// Whether `slot` held a hold at each show, when one is watched.
    pub(super) slot: Option<&'static HeldSlot>,
    pub(super) held_at_show: Vec<bool>,
    /// The check that fails, at its stage, and the touch a debug build forces.
    pub(super) touch_fails: Option<(TakeStage, ShellTouch)>,
    pub(super) forced: Option<ShellTouch>,
}

impl Default for Recorder {
    fn default() -> Recorder {
        Recorder {
            steps: Vec::new(),
            state: Some(2),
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
        }
    }
}

impl ShellHands for Recorder {
    fn taskbar_state(&mut self) -> Option<u32> {
        self.steps.push("read".to_owned());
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
        self.record_writes
    }
    fn write_release(&mut self, end: LastEnd) -> bool {
        self.steps.push(format!("release {end:?}"));
        self.record_writes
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

pub(super) fn steps(hands: &Recorder) -> Vec<&str> {
    hands.steps.iter().map(String::as_str).collect()
}

#[test]
fn a_take_records_before_it_changes_anything() {
    let mut hands = Recorder::default();
    let hold = take_over(&mut hands, (14212, 99), 1_000).expect("taken");
    let take = ["read", "guardian", "hold 2 3", "watch", "set 3", "await", "read", "hide", "await hidden", "bands", "take tray"];
    assert_eq!(steps(&hands), take);
    assert_eq!(hold, Hold { owner_id: 14212, owner_started: 99, before: 2, applied: 2 | AUTO_HIDE, taken_at: 1_000 });
    let mut already = Recorder { state: Some(3), ..Recorder::default() };
    take_over(&mut already, (1, 1), 0).expect("taken");
    assert_eq!(already.steps[2], "hold 3 3", "auto-hide already on is put back on");
}

#[test]
fn a_take_settles_the_bands_once_the_taskbar_is_hidden_and_before_the_tray_is_first() {
    let mut hands = Recorder::default();
    take_over(&mut hands, (1, 1), 0).expect("taken");
    let at = |step: &str| hands.steps.iter().position(|taken| taken == step).expect(step);
    assert!(at("set 3") < at("bands") && at("hide") < at("bands"), "after auto-hide and the hide");
    assert!(at("bands") < at("take tray"), "while the shell's appbar calls still reach Explorer");
    let mut not_hidden = Recorder { taskbars: false, ..Recorder::default() };
    assert_eq!(take_over(&mut not_hidden, (1, 1), 0), Err(TakeRefusal::NotHidden));
    assert!(!steps(&not_hidden).contains(&"bands"), "a take that hides nothing settles no band");
}

#[test]
fn a_take_that_cannot_record_changes_nothing() {
    let mut unread = Recorder { state: None, ..Recorder::default() };
    assert_eq!(take_over(&mut unread, (1, 1), 0), Err(TakeRefusal::StateUnread));
    assert_eq!(steps(&unread), ["read"]);
    let mut no_record = Recorder { record_writes: false, ..Recorder::default() };
    assert_eq!(take_over(&mut no_record, (1, 1), 0), Err(TakeRefusal::NoRecord));
    assert_eq!(steps(&no_record), ["read", "guardian", "hold 2 3"], "no record, no takeover");
}

#[test]
fn every_way_back_shows_the_taskbar_first_and_records_its_own_end_last() {
    let ends = [
        (WayBack::TurnedOff, "release Clean"),
        (WayBack::TrialRanOut, "release Clean"),
        (WayBack::Quit, "release Clean"),
        (WayBack::ClosedFromOutside, "release Clean"),
        (WayBack::SessionEnd, "release Clean"),
        (WayBack::ResetAll, "release Clean"),
        (WayBack::ShownAgain, "release Clean"),
        (WayBack::TrayLost, "release Clean"),
        (WayBack::RestoreCommand, "release Unknown"),
        (WayBack::Panic, "release Crash"),
        (WayBack::NextLaunch, "release Unknown"),
        (WayBack::Guardian, "release Crash"),
        (WayBack::Hang, "release Hang"),
        (WayBack::WindowsChanged(ShellTouch::ShowEvents), "release Clean"),
    ];
    for (way, release) in ends {
        let mut hands = Recorder { state: Some(3), ..Recorder::default() };
        let back = give_back(&mut hands, Some(2), way.last_end());
        assert_eq!(steps(&hands), ["show", "tray", "set 2", "read", release], "{way:?}");
        assert!(back.put_back && back.recorded, "{way:?}");
        assert_eq!(hands.state, Some(2), "{way:?}");
    }
}

#[test]
fn a_give_back_that_does_not_land_is_tried_once_more_and_never_recorded_clean_unchecked() {
    let mut once = Recorder { state: Some(3), sets_ignored: 1, ..Recorder::default() };
    let back = give_back(&mut once, Some(2), LastEnd::Clean);
    assert_eq!(steps(&once), ["show", "tray", "set 2", "read", "pause 2", "set 2", "read", "release Clean"]);
    assert!(back.put_back && back.recorded);
    let mut never = Recorder { state: Some(3), sets_ignored: 2, ..Recorder::default() };
    let back = give_back(&mut never, Some(2), LastEnd::Clean);
    assert_eq!(steps(&never), ["show", "tray", "set 2", "read", "pause 2", "set 2", "read"], "the record stays held");
    assert!(!back.put_back && !back.recorded);
}

#[test]
fn a_give_back_with_no_known_original_changes_no_setting() {
    let mut hands = Recorder { state: Some(3), ..Recorder::default() };
    let back = give_back(&mut hands, None, LastEnd::Unknown);
    assert_eq!(steps(&hands), ["show", "tray", "release Unknown"]);
    assert!(back.put_back && back.recorded);
    assert_eq!(hands.state, Some(3), "auto-hide left as it is");
}

#[test]
fn what_is_put_back_is_the_state_before_unless_someone_changed_it_since() {
    let hold = Hold { owner_id: 1, owner_started: 1, before: 2, applied: 3, taken_at: 0 };
    assert_eq!(original_of(&hold, Some(3)), 2);
    assert_eq!(original_of(&hold, Some(0)), 0, "turned off by hand while held");
    assert_eq!(original_of(&hold, None), 2);
}

#[test]
fn a_start_after_hexway_was_ended_puts_the_taskbar_back_and_records_an_unknown_end() {
    let hold = Hold { owner_id: 1, owner_started: 1, before: 0, applied: 1, taken_at: 0 };
    let read = RecordRead::Here(RestoreRecord { hold: Some(hold), ..RestoreRecord::default() });
    let mut hands = Recorder { state: Some(1), hidden: true, ..Recorder::default() };
    let settled = settle(&mut hands, &read, WayBack::NextLaunch.last_end(), |_, _| false);
    assert_eq!(settled, Settled::Restored { checked: true });
    assert_eq!(steps(&hands), ["read", "show", "tray", "set 0", "read", "release Unknown"]);
    let mut running = Recorder::default();
    assert_eq!(settle(&mut running, &read, LastEnd::Unknown, |_, _| true), Settled::HolderRuns);
    assert_eq!(steps(&running), ["read"], "a live holder's hold is its own");
}

#[test]
fn a_damaged_or_lost_record_only_shows_the_taskbar_and_a_foreign_one_is_set_aside() {
    let mut damaged = Recorder { state: Some(3), hidden: true, ..Recorder::default() };
    assert_eq!(settle(&mut damaged, &RecordRead::Damaged, LastEnd::Unknown, |_, _| false), Settled::ShownOnly);
    assert_eq!(steps(&damaged), ["read", "aside Damaged", "show", "tray", "release Unknown"]);
    assert_eq!(damaged.state, Some(3));
    let mut lost = Recorder { hidden: true, ..Recorder::default() };
    assert_eq!(settle(&mut lost, &RecordRead::Absent, LastEnd::Unknown, |_, _| false), Settled::ShownOnly);
    assert_eq!(steps(&lost), ["read", "show", "tray", "release Unknown"]);
    let mut foreign = Recorder::default();
    assert_eq!(settle(&mut foreign, &RecordRead::Foreign, LastEnd::Unknown, |_, _| false), Settled::Foreign);
    assert_eq!(steps(&foreign), ["read", "aside Foreign"], "nothing of this PC changes");
    let mut foreign_hidden = Recorder { state: Some(3), hidden: true, ..Recorder::default() };
    assert_eq!(settle(&mut foreign_hidden, &RecordRead::Foreign, LastEnd::Unknown, |_, _| false), Settled::ShownOnly);
    assert_eq!(steps(&foreign_hidden), ["read", "aside Foreign", "show", "tray", "release Unknown"], "shown at the first start");
    assert_eq!(foreign_hidden.state, Some(3), "no setting changed");
    let mut nothing = Recorder::default();
    assert_eq!(settle(&mut nothing, &RecordRead::Absent, LastEnd::Unknown, |_, _| false), Settled::Nothing);
    assert_eq!(steps(&nothing), ["read"]);
}

#[test]
fn an_answer_that_cannot_be_trusted_is_never_taken_for_a_put_back() {
    // Hexway's own tray window would answer for Explorer's: the state reads
    // as unknown, so the give-back is unchecked and the record stays held.
    let mut hands = Recorder { state: None, sets_ignored: 2, ..Recorder::default() };
    let back = give_back(&mut hands, Some(0), LastEnd::Crash);
    assert!(!back.put_back && !back.recorded);
    assert!(!steps(&hands).contains(&"release Crash"), "the next start tries again");
}
