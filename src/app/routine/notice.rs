//! What the chip shows while no run does: a quick command that failed, and
//! why, or a line about a hive or the Bluetooth guard, which may offer one
//! button and may say it failed. A line goes on its own once its time is up.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{ENDED_SHOWN_FOR, RoutineRunner};
use crate::ui::LineOffer;
use crate::ui::copy::Phrase;

/// A notice the chip shows with no run: a quick command that failed, or a
/// line, which may offer one button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct Notice {
    pub(super) name: Phrase,
    pub(super) line: Phrase,
    pub(super) until: Instant,
    pub(super) failed: bool,
    pub(super) offer: Option<LineOffer>,
    /// A line about a colour: its swatch, and a second line under it.
    pub(super) swatch: Option<(u8, u8, u8)>,
    pub(super) note: Option<Phrase>,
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
            offer: None,
            swatch: None,
            note: None,
        });
    }

    /// Show a line on the chip for `shown_for` while no run shows, with the
    /// button `offer` names, if any. A run under way keeps the chip.
    pub(in crate::app) fn note_line(
        &mut self,
        line: Phrase,
        offer: Option<LineOffer>,
        shown_for: Duration,
        now: Instant,
    ) {
        self.notice = Some(Notice {
            name: Phrase::default(),
            line,
            until: now + shown_for,
            failed: false,
            offer,
            swatch: None,
            note: None,
        });
    }

    /// Show a line about a colour for `shown_for` while no run shows: the
    /// colour's swatch before it, `note` under it when there is one, and the
    /// button `offer`, such as the colour history's after a pick.
    pub(in crate::app) fn note_colour_line(
        &mut self,
        (line, swatch, note): (Phrase, (u8, u8, u8), Option<Phrase>),
        offer: Option<LineOffer>,
        shown_for: Duration,
        now: Instant,
    ) {
        self.note_line(line, offer, shown_for, now);
        if let Some(notice) = self.notice.as_mut() {
            notice.swatch = Some(swatch);
            notice.note = note;
        }
    }

    /// Show a line saying something failed, with the critical pip, as
    /// `note_line` does.
    pub(in crate::app) fn note_failed_line(&mut self, line: Phrase, offer: Option<LineOffer>, shown_for: Duration, now: Instant) {
        self.note_line(line, offer, shown_for, now);
        if let Some(notice) = self.notice.as_mut() {
            notice.failed = true;
        }
    }

    /// Take back the Undo the line on the chip offers, keeping the line.
    /// Returns whether one was offered.
    pub(in crate::app) fn withdraw_undo(&mut self) -> bool {
        match self.notice.as_mut().filter(|notice| notice.offer == Some(LineOffer::Undo)) {
            Some(notice) => {
                notice.offer = None;
                true
            }
            None => false,
        }
    }

    /// The button the line on the chip offers, if a line shows.
    pub(in crate::app) fn line_offer(&self) -> Option<Option<LineOffer>> {
        self.notice.as_ref().map(|notice| notice.offer)
    }

    /// Take the line off the chip when it offers `offer`.
    pub(in crate::app) fn withdraw_line(&mut self, offer: LineOffer) {
        if self.notice.as_ref().is_some_and(|notice| notice.offer == Some(offer)) {
            self.notice = None;
        }
    }
}
