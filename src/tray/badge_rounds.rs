//! The badge book's rounds of asks and its overlay descriptions. When the
//! role is taken again, the apps are asked to send their badges again and
//! the book keeps what it holds for a grace: each part sent again in that
//! time is confirmed, and at its end every part not confirmed goes. An
//! overlay's description comes right after its icon, in the same call of
//! the app's, and goes with the next icon or the overlay's clear.

// -- Crate Imports --
use super::admission::Refusal;
use super::badges::{BadgeBook, BadgeChange, REPLAY_GRACE};
use super::identity::ProcessStamp;
use crate::ui::copy::ShownText;

impl<P: Clone> BadgeBook<P> {
    /// The apps are asked to send their badges again at `now`: a new round
    /// begins, its grace ending `REPLAY_GRACE` later. A round begun while
    /// another's grace runs replaces it.
    pub(crate) fn begin_replay(&mut self, now: u64) -> u64 {
        self.begin_round();
        self.grace_until = Some(now + REPLAY_GRACE);
        REPLAY_GRACE
    }

    /// A new round of asks begins, with no grace: the book goes out again so
    /// the bar knows what comes next is sent again.
    pub(crate) fn begin_round(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.mark(BadgeChange::default());
    }

    /// The round of asks the book is in.
    pub(crate) fn round(&self) -> u32 {
        self.epoch
    }

    /// The grace may have ended at `now`: every part not sent again in the
    /// round goes. Returns the time still left when it has not ended; the
    /// timer that asks can come early.
    pub(crate) fn end_replay(&mut self, now: u64) -> Option<u64> {
        let until = self.grace_until?;
        if now < until {
            return Some(until - now);
        }
        self.grace_until = None;
        let epoch = self.epoch;
        let (mut overlay_gone, mut progress_gone) = (false, false);
        for record in &mut self.records {
            if record.overlay.as_ref().is_some_and(|overlay| overlay.confirmed != epoch) {
                record.overlay = None;
                overlay_gone = true;
            }
            if record.progress.is_some_and(|progress| progress.confirmed != epoch) {
                record.progress = None;
                progress_gone = true;
            }
        }
        self.records.retain(|record| !record.is_empty());
        if overlay_gone || progress_gone {
            self.mark(BadgeChange { born: false, overlay: overlay_gone });
        }
        None
    }

    /// The overlay of `window` is described as `text`, or not at all. A
    /// window with no overlay, or one now of another process, keeps nothing
    /// and is refused.
    pub(crate) fn describe(
        &mut self,
        window: isize,
        text: Option<ShownText>,
        owner_of: &dyn Fn(isize) -> Option<ProcessStamp>,
    ) -> Result<(), Refusal> {
        let stamp = owner_of(window);
        let overlay = self
            .records
            .iter_mut()
            .filter(|record| record.window == window && Some(record.process) == stamp)
            .find_map(|record| record.overlay.as_mut());
        let Some(overlay) = overlay else {
            if text.is_some() {
                self.note_refusal(Refusal::BadgeWindow);
                return Err(Refusal::BadgeWindow);
            }
            return Ok(());
        };
        if overlay.description != text {
            overlay.description = text;
            self.mark(BadgeChange::default());
        }
        Ok(())
    }
}
