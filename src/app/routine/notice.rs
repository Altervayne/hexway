//! What the chip shows while no run does: a quick command that failed, and
//! why, or a line about a hive or the Bluetooth guard, which may offer one
//! button and may say it failed. A line goes on its own once its time is up;
//! one that must be seen counts that time from when the chip is free.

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
    pub(super) shown_for: Duration,
    /// When it goes; none while it waits for the chip to be free.
    pub(super) until: Option<Instant>,
    pub(super) failed: bool,
    pub(super) offer: Option<LineOffer>,
    /// A line about a colour: its swatch, and a second line under it.
    pub(super) swatch: Option<(u8, u8, u8)>,
    pub(super) note: Option<Phrase>,
}

impl Notice {
    /// Whether it waits for the chip to be free.
    pub(super) fn waits(&self) -> bool {
        self.until.is_none()
    }
}

impl RoutineRunner {
    /// Show a notice on the chip while no run shows: a quick command that
    /// failed, and why.
    pub(in crate::app) fn notify(&mut self, name: Phrase, line: Phrase, now: Instant) {
        self.notice = Some(Notice {
            name,
            line,
            shown_for: ENDED_SHOWN_FOR,
            until: Some(now + ENDED_SHOWN_FOR),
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
            shown_for,
            until: Some(now + shown_for),
            failed: false,
            offer,
            swatch: None,
            note: None,
        });
    }

    /// Show a line as `note_line` does, its time counted from when no run
    /// holds the chip: it is never over before it was seen.
    pub(in crate::app) fn note_seen_line(&mut self, line: Phrase, offer: Option<LineOffer>, shown_for: Duration, now: Instant) {
        self.note_line(line, offer, shown_for, now);
        if let Some(notice) = self.notice.as_mut().filter(|_| self.run.is_some()) {
            notice.until = None;
        }
    }

    /// Show a line as `note_seen_line` does, after the line on the chip, if
    /// there is one.
    pub(in crate::app) fn note_line_after(&mut self, line: Phrase, offer: Option<LineOffer>, shown_for: Duration, now: Instant) {
        let shown = self.notice.take();
        self.note_line(line, offer, shown_for, now);
        if let Some(notice) = self.notice.as_mut() {
            notice.until = None;
        }
        if shown.is_some() {
            self.next_notice = std::mem::replace(&mut self.notice, shown);
        }
    }

    /// Take the line off the chip; the one waiting for that follows.
    pub(super) fn drop_notice(&mut self) {
        self.notice = self.next_notice.take();
    }

    /// The moment moved to `now`: a line whose time is up goes, and one that
    /// waited for the chip starts its time once no run holds it.
    pub(super) fn tick_notice(&mut self, now: Instant) {
        if self.notice.as_ref().and_then(|notice| notice.until).is_some_and(|until| now >= until) {
            self.drop_notice();
        }
        let free = self.run.is_none();
        if let Some(notice) = self.notice.as_mut().filter(|notice| free && notice.waits()) {
            notice.until = Some(now + notice.shown_for);
        }
    }

    /// When the line on the chip next wants waking: at once for one whose
    /// time has not started on a free chip.
    pub(super) fn notice_wake(&self, now: Instant) -> Option<Instant> {
        let notice = self.notice.as_ref()?;
        notice.until.or(self.run.is_none().then_some(now))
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
            self.drop_notice();
        }
    }
}
