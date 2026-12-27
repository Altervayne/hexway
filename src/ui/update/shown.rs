//! What the surfaces read of the update's state: the card, the details
//! window, About's row and the line after an update.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::facts::{CheckFailure, UpdateFailure, UpdateMoment, UpdateWait};
use super::said::Said;
use super::state::{Notes, Stage, UPDATE_COUNTDOWN, UpdateState};
use crate::config::{UpdateNotice, UpdateVersion};

/// What the card shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardShown {
    /// A newer version, `metered` when the connection counts the download.
    Found { metered: bool },
    Downloading { received: u64 },
    /// `seconds` before Setup starts.
    Ready { seconds: u64 },
    Asking,
    Waiting(UpdateWait),
    Failed(UpdateFailure),
}

/// What About's row says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutUpdates {
    /// Nothing asked yet.
    NeverChecked,
    Asking,
    UpToDate { at: UpdateMoment },
    /// `under_way` once it was asked for: it is not asked for twice.
    Found { version: UpdateVersion, at: Option<UpdateMoment>, under_way: bool },
    /// A newer version this copy cannot install by itself.
    FoundElsewhere { version: UpdateVersion },
    Skipped { version: UpdateVersion },
    Failed { at: UpdateMoment, why: CheckFailure },
    Updated { from: UpdateVersion, at: UpdateMoment },
}

/// The notes a details window shows, and for what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetailsShown<'state> {
    pub notice: &'state UpdateNotice,
    pub kind: DetailsKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailsKind {
    /// A version offered to the one running.
    /// `under_way` once Update was asked for.
    Offered { running: UpdateVersion, skipped: bool, updates_itself: bool, under_way: bool },
    /// The version running, installed at `at`.
    Installed { at: UpdateMoment },
}

impl UpdateState {
    /// The card to show at `now`; `None` while there is nothing to say, or the
    /// details window has its place.
    pub fn card(&self, now: Instant) -> Option<CardShown> {
        let offer = self.offer.as_ref()?;
        if self.put_off || self.notes.is_some() || !self.updates_itself {
            return None;
        }
        match self.stage {
            Stage::Offered if self.skipped == Some(offer.version) => None,
            Stage::Offered => Some(CardShown::Found { metered: self.metered }),
            Stage::Downloading { received } => Some(CardShown::Downloading { received: received.min(offer.size) }),
            Stage::Ready { starts } => {
                let left = starts.map_or(UPDATE_COUNTDOWN, |starts| starts.saturating_duration_since(now));
                Some(CardShown::Ready { seconds: left.as_millis().div_ceil(1000) as u64 })
            }
            Stage::Waiting { said: Said::Gone, .. } | Stage::Starting => None,
            Stage::Waiting { why, .. } => Some(CardShown::Waiting(why)),
            Stage::Asking => Some(CardShown::Asking),
            Stage::Failed(why) => Some(CardShown::Failed(why)),
        }
    }

    /// The version offered, whatever shows it.
    pub fn offer(&self) -> Option<&UpdateNotice> {
        self.offer.as_ref()
    }

    pub fn running(&self) -> UpdateVersion {
        self.running
    }

    /// Whether it goes on by itself, with nothing to ask for.
    fn under_way(&self) -> bool {
        matches!(self.stage, Stage::Downloading { .. } | Stage::Ready { .. } | Stage::Starting)
    }

    /// Whether the line that says what version runs now is due.
    pub fn line(&self) -> bool {
        self.updated.is_some() && self.line != Said::Gone
    }

    /// What the details window shows, while it is asked for.
    pub fn details(&self) -> Option<DetailsShown<'_>> {
        match self.notes? {
            Notes::Installed => self.updated.as_ref().map(|updated| DetailsShown {
                notice: &updated.notice,
                kind: DetailsKind::Installed { at: updated.at },
            }),
            Notes::Offered => self.offer.as_ref().map(|notice| DetailsShown {
                notice,
                kind: DetailsKind::Offered {
                    running: self.running,
                    skipped: self.skipped == Some(notice.version),
                    updates_itself: self.updates_itself,
                    under_way: self.under_way(),
                },
            }),
        }
    }

    /// What About says now.
    pub fn about(&self) -> AboutUpdates {
        if self.asking {
            return AboutUpdates::Asking;
        }
        if let Some((at, why)) = self.check_failed {
            return AboutUpdates::Failed { at, why };
        }
        match (&self.offer, &self.updated, self.last) {
            (Some(offer), ..) if !self.updates_itself => AboutUpdates::FoundElsewhere { version: offer.version },
            (Some(offer), ..) if self.skipped == Some(offer.version) => AboutUpdates::Skipped { version: offer.version },
            (Some(offer), _, at) => AboutUpdates::Found { version: offer.version, at, under_way: self.under_way() },
            (None, Some(updated), _) => AboutUpdates::Updated { from: updated.from, at: updated.at },
            (None, None, Some(at)) => AboutUpdates::UpToDate { at },
            (None, None, None) => AboutUpdates::NeverChecked,
        }
    }
}
