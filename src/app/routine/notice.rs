//! What the chip shows while no run does: a quick command that failed, and
//! why, or a line about a hive, which may offer to undo what it says. A line
//! goes on its own once its time is up.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{ENDED_SHOWN_FOR, RoutineRunner};
use crate::ui::copy::Phrase;

/// A notice the chip shows with no run: a quick command that failed, or a
/// line about a hive, which may offer to undo what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct Notice {
    pub(super) name: Phrase,
    pub(super) line: Phrase,
    pub(super) until: Instant,
    pub(super) failed: bool,
    pub(super) undo: bool,
}

impl RoutineRunner {
    /// Show a notice on the chip while no run shows: a quick command that
    /// failed, and why.
    pub(in crate::app) fn notify(&mut self, name: Phrase, line: Phrase, now: Instant) {
        self.notice = Some(Notice {
            name,
            line,
            until: now + ENDED_SHOWN_FOR,
            failed: true,
            undo: false,
        });
    }

    /// Show a line on the chip for `shown_for` while no run shows, offering
    /// Undo when `undo` says so. A run under way keeps the chip.
    pub(in crate::app) fn note_line(
        &mut self,
        line: Phrase,
        undo: bool,
        shown_for: Duration,
        now: Instant,
    ) {
        self.notice = Some(Notice {
            name: Phrase::default(),
            line,
            until: now + shown_for,
            failed: false,
            undo,
        });
    }

    /// Take back the Undo the line on the chip offers, keeping the line.
    /// Returns whether one was offered.
    pub(in crate::app) fn withdraw_undo(&mut self) -> bool {
        match self.notice.as_mut().filter(|notice| notice.undo) {
            Some(notice) => {
                notice.undo = false;
                true
            }
            None => false,
        }
    }
}
