//! Replacing the Windows taskbar, apart from the app state that runs it:
//! taking its place and every way it comes back, as ordered steps over
//! hands a test can fake; the one owner of the hold, which gives the
//! taskbar back however Hexway ends; what a start does about a hold nobody
//! gave back; the trial and the cap on hiding it again; the looks at the
//! bars' bands and the repair of a bar pushed off its edge; the
//! windowless `--restore-shell`; the watch of the restore record's folder; and the self-checks of what a hold asks of
//! Explorer with no documented contract.

// Submodules.
mod band_check;
mod band_follow;
mod band_push;
mod band_push_log;
mod commands;
mod failure_lines;
mod hold_look;
mod probe_check;
mod process_hands;
#[cfg(test)]
mod record_end_tests;
mod record_watch;
#[cfg(test)]
mod record_watch_tests;
#[cfg(test)]
pub(in crate::app) mod recorder_harness;
mod recovery;
mod restore_guard;
mod settle_again;
mod start_retry;
#[cfg(test)]
mod take_check_tests;
#[cfg(test)]
mod show_watch_tests;
mod touch_check;
#[cfg(test)]
mod touch_check_tests;
mod trial;
mod way_back;
#[cfg(test)]
mod way_back_tests;
mod win_key_choice;
#[cfg(test)]
mod win_key_choice_tests;
#[cfg(test)]
mod win_key_write_tests;

pub(in crate::app) use band_check::{BAND_LOOKS, BandCheck, BandLook, band_matches};
pub(in crate::app) use band_follow::{BandFollow, BandStep};
pub(in crate::app) use band_push::{
    EdgeBands, Occupant, RepairBudget, RepairStep, SHOW_LIMIT, SHOW_POLL, ShowEnd, occupant_of, push_of, show_end,
    steps_allowed,
};
pub(in crate::app) use band_push_log::{
    BandsLog, BarBand, LOG_CAP, LOG_FILE_NAME, PushReport, PushedEdge, append_capped, edge_name, look_label, occupant_text, report_lines, taskbar_text,
};
pub use commands::restore_shell;
pub(in crate::app) use failure_lines::{
    BY_GIVE_BACK, BY_GUARDIAN, BY_SETUP, BY_START, BY_TAKE, BY_UNINSTALL, fight_detail, give_back_detail, guardian_lost_detail, lock_held_detail,
    refusal_detail, restart_detail, settled_detail, unsettled_detail,
};
pub(in crate::app) use commands::{SETTLE_WAIT, process_hands, settle_record_locked, settle_record_once, this_installation};
pub(in crate::app) use process_hands::{say_end_not_noted, unix_now};
pub use recovery::Settled;
pub(in crate::app) use record_watch::{EndStep, RecordWatch, RecordWatchSide, record_gone};
pub(in crate::app) use probe_check::{ProbeVerdict, judge_icon_probes, probe_verdict_word, touch_inconclusive_line};
pub(in crate::app) use recovery::{SETTLE_BOUND, may_take, may_take_by_itself, settle};
pub(in crate::app) use restore_guard::{HELD, Held, RestoreGuard, note_session_end, restore_held, restore_on_panic};
pub(in crate::app) use settle_again::{DueStep, GiveBackDue, SETTLE_LOOK_EVERY, hold_stands, settle_again_within};
pub(in crate::app) use start_retry::{RetryStep, StartRetry, explorer_starting};
#[cfg(test)]
pub(in crate::app) use start_retry::EXPLORER_STARTING;
pub(in crate::app) use touch_check::{
    CommandStep, ShellTouch, TakeStage, TouchOutcome, UnheardShows, forced_failure, judge_appbar_copy, judge_tray_command, taskbar_not_ready_line,
    touch_detail, touch_failed_line, verdict,
};
pub(in crate::app) use trial::{RehideStep, RehideWatch, TakeoverPhase, TrialStep};
pub(in crate::app) use hold_look::{HoldLook, bring_back, follows_given_back, look_at_hold};
pub(in crate::app) use way_back::{ShellHands, TakeRefusal, WayBack, rehide_after_restart, take_over};
#[cfg(test)]
pub(in crate::app) use way_back::RETRY_AFTER;
pub(in crate::app) use win_key_choice::{KeyChoice, KeySwitch, keep_keys, key_switch, owner_of};
