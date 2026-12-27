//! The state of Hexway's own update, between the worker that asks, downloads
//! and starts Setup and the surfaces that show it: the card, the details
//! window, About's rows and the line after an update. It takes the worker's
//! events, the person's acts and the time, and gives back at most one command
//! each. It never starts Setup while something runs that the restart would
//! end, and counts down only while the card is on screen, so the taskbar never
//! goes away unannounced. The surfaces read it; they decide nothing.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::facts::{
    CheckFailure, UpdateAct, UpdateCommand, UpdateEvent, UpdateFailure, UpdateMoment, UpdateWait, Updated,
};
use super::said::Said;
use super::shown::CardShown;
use crate::config::{UpdateNotice, UpdateVersion};

/// How long the card counts before Setup starts.
pub(super) const UPDATE_COUNTDOWN: Duration = Duration::from_secs(10);

/// How far the version offered is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Offered,
    Downloading { received: u64 },
    /// The file is there; it starts at `starts`, set while the card is seen.
    Ready { starts: Option<Instant> },
    Waiting { why: UpdateWait, said: Said },
    /// What it waited for ended: it asks again, with no countdown.
    Asking,
    /// Setup was asked for: it quits Hexway, or the start fails.
    Starting,
    Failed(UpdateFailure),
}

/// Which notes the details window holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Notes {
    Offered,
    Installed,
}

/// The state of the update.
#[derive(Clone, Debug)]
pub struct UpdateState {
    pub(super) running: UpdateVersion,
    /// The copy Setup installed: another one only says a version is there.
    pub(super) updates_itself: bool,
    pub(super) offer: Option<UpdateNotice>,
    pub(super) stage: Stage,
    /// Later was said, or the answer already showed where it was asked.
    pub(super) put_off: bool,
    pub(super) skipped: Option<UpdateVersion>,
    pub(super) notes: Option<Notes>,
    pub(super) asking: bool,
    /// The person asked for the check under way.
    pub(super) by_hand: bool,
    pub(super) last: Option<UpdateMoment>,
    pub(super) check_failed: Option<(UpdateMoment, CheckFailure)>,
    pub(super) updated: Option<Updated>,
    /// The line after an update.
    pub(super) line: Said,
    pub(super) metered: bool,
    pub(super) busy: Option<UpdateWait>,
    /// When the card last changed under the pointer.
    pub(super) changed: Option<Instant>,
}

impl UpdateState {
    pub fn new(running: UpdateVersion, updates_itself: bool) -> UpdateState {
        UpdateState {
            running,
            updates_itself,
            offer: None,
            stage: Stage::Offered,
            put_off: false,
            skipped: None,
            notes: None,
            asking: false,
            by_hand: false,
            last: None,
            check_failed: None,
            updated: None,
            line: Said::Gone,
            metered: false,
            busy: None,
            changed: None,
        }
    }

    /// Take what the worker tells at `now`.
    pub fn hear(&mut self, event: UpdateEvent, now: Instant) {
        let before = self.card(now);
        match event {
            UpdateEvent::Remembered { last, skipped } => (self.last, self.skipped) = (last, skipped),
            UpdateEvent::CheckStarted => (self.asking, self.by_hand) = (true, false),
            UpdateEvent::Answered { at, offer } => self.answered(at, offer),
            UpdateEvent::CheckFailed { at, why } => (self.asking, self.check_failed) = (false, Some((at, why))),
            UpdateEvent::Metered(metered) => self.metered = metered,
            UpdateEvent::Received(bytes) => {
                if let Stage::Downloading { received } = &mut self.stage {
                    *received = bytes.max(*received);
                }
            }
            UpdateEvent::Downloaded => {
                if matches!(self.stage, Stage::Downloading { .. }) {
                    self.stage = self.busy.map_or(Stage::Ready { starts: None }, waiting);
                }
            }
            UpdateEvent::Failed(why) => {
                if matches!(self.stage, Stage::Downloading { .. } | Stage::Starting) {
                    self.stage = Stage::Failed(why);
                }
            }
            UpdateEvent::Busy(busy) => self.busy_now(busy),
            UpdateEvent::LaterOver => self.put_off = false,
            UpdateEvent::Updated(updated) => (self.updated, self.line) = (Some(updated), Said::NotYet),
            UpdateEvent::SetupEnded => self.stage = if self.stage == Stage::Starting { Stage::Asking } else { self.stage },
            UpdateEvent::NotFinished { offer } => {
                (self.offer, self.stage, self.put_off) = (Some(offer), Stage::Failed(UpdateFailure::NotFinished), false);
            }
        }
        self.note_change(before, now);
    }

    /// Take what the person does at `now`, and give back what to carry out.
    pub fn act(&mut self, act: UpdateAct, now: Instant) -> Option<UpdateCommand> {
        let before = self.card(now);
        let command = self.take_act(act);
        self.note_change(before, now);
        command
    }

    /// `act` chosen on the card, unless the card changed less than
    /// `double_click` ago: the second click of two never lands on the button
    /// that took the first one's place.
    pub fn act_on_card(&mut self, act: UpdateAct, now: Instant, double_click: Duration) -> Option<UpdateCommand> {
        let settled = self.changed.is_none_or(|changed| now.duration_since(changed) >= double_click);
        settled.then(|| self.act(act, now)).flatten()
    }

    /// The time went on to `now`, the pointer on the card or on the line
    /// (`pointed`).
    pub fn tick(&mut self, now: Instant, pointed: bool) -> Option<UpdateCommand> {
        self.line.tick(now, pointed);
        let hidden = self.card(now).is_none();
        match &mut self.stage {
            Stage::Waiting { said, .. } => said.tick(now, pointed),
            Stage::Ready { starts: Some(starts) } if now >= *starts && !hidden => {
                self.stage = Stage::Starting;
                return Some(UpdateCommand::StartSetup);
            }
            _ => {}
        }
        None
    }

    /// The card came on screen, or left it: the countdown and the wait's words
    /// run only while it is there.
    pub fn card_seen(&mut self, seen: bool, now: Instant) {
        match &mut self.stage {
            Stage::Ready { starts } if seen => _ = starts.get_or_insert(now + UPDATE_COUNTDOWN),
            Stage::Ready { starts } => *starts = None,
            Stage::Waiting { said, .. } => said.seen(seen, now),
            _ => {}
        }
    }

    /// The line after an update came on screen, or left it.
    pub fn line_seen(&mut self, seen: bool, now: Instant) {
        self.line.seen(seen, now);
    }

    /// How long after `now` `tick` has something to do or to show.
    pub fn next_wake(&self, now: Instant) -> Option<Duration> {
        let stage = match self.stage {
            // The seconds left change on whole seconds before the start.
            Stage::Ready { starts: Some(starts) } => {
                let part = starts.saturating_duration_since(now).subsec_nanos();
                Some(now + Duration::from_nanos(part.into()).max(Duration::from_millis(1)))
            }
            Stage::Waiting { said, .. } => said.wake(),
            _ => None,
        };
        let next = [stage, self.line.wake()].into_iter().flatten().min()?;
        Some(next.saturating_duration_since(now))
    }

    fn answered(&mut self, at: UpdateMoment, offer: Option<UpdateNotice>) {
        let by_hand = std::mem::take(&mut self.by_hand);
        (self.asking, self.last, self.check_failed) = (false, Some(at), None);
        // A version under way is not swapped for another.
        if !matches!(self.stage, Stage::Offered | Stage::Failed(_)) {
            return;
        }
        let version = |notice: &Option<UpdateNotice>| notice.as_ref().map(|notice| notice.version);
        if version(&offer) != version(&self.offer) {
            // The answer to a check by hand shows in About, where it was asked.
            self.put_off = by_hand;
            self.stage = Stage::Offered;
            self.notes = self.notes.filter(|notes| *notes == Notes::Installed);
        }
        self.offer = offer;
    }

    fn busy_now(&mut self, busy: Option<UpdateWait>) {
        self.busy = busy;
        self.stage = match (self.stage, busy) {
            (Stage::Ready { .. }, Some(why)) => waiting(why),
            (Stage::Waiting { said, .. }, Some(why)) => Stage::Waiting { why, said },
            (Stage::Waiting { .. }, None) => Stage::Asking,
            (stage, _) => stage,
        };
    }

    fn take_act(&mut self, act: UpdateAct) -> Option<UpdateCommand> {
        let under_way = matches!(self.stage, Stage::Downloading { .. } | Stage::Starting);
        match act {
            UpdateAct::Check if self.asking => None,
            UpdateAct::Check => {
                (self.asking, self.by_hand) = (true, true);
                Some(UpdateCommand::Check)
            }
            UpdateAct::Details | UpdateAct::CloseDetails => {
                self.notes = self.offer.as_ref().filter(|_| act == UpdateAct::Details).map(|_| Notes::Offered);
                None
            }
            UpdateAct::WhatIsNew | UpdateAct::CloseLine => {
                if act == UpdateAct::WhatIsNew {
                    self.notes = self.updated.as_ref().map(|_| Notes::Installed);
                }
                self.line = Said::Gone;
                None
            }
            UpdateAct::Cancel if matches!(self.stage, Stage::Downloading { .. }) => {
                self.stage = Stage::Offered;
                Some(UpdateCommand::StopDownload)
            }
            UpdateAct::ShowEditor => {
                if let Stage::Waiting { said, .. } = &mut self.stage {
                    *said = Said::Gone;
                }
                Some(UpdateCommand::ShowEditor)
            }
            UpdateAct::DownloadPage => {
                self.put_off = true;
                Some(UpdateCommand::OpenDownloadPage)
            }
            _ if under_way || self.offer.is_none() => None,
            UpdateAct::Later => {
                (self.stage, self.put_off, self.notes) = (Stage::Offered, true, None);
                None
            }
            UpdateAct::Skip => {
                self.skipped = self.offer.as_ref().map(|offer| offer.version);
                (self.stage, self.notes) = (Stage::Offered, None);
                self.skipped.map(UpdateCommand::Skip)
            }
            UpdateAct::Update | UpdateAct::TryAgain => self.go_on(),
            UpdateAct::Cancel => None,
        }
    }

    /// Update was clicked: the next step from where it is.
    fn go_on(&mut self) -> Option<UpdateCommand> {
        (self.put_off, self.notes) = (false, None);
        if !self.updates_itself {
            return Some(UpdateCommand::OpenDownloadPage);
        }
        match (self.stage, self.busy) {
            (Stage::Offered | Stage::Failed(_), _) => {
                self.stage = Stage::Downloading { received: 0 };
                Some(UpdateCommand::Download)
            }
            (_, Some(why)) => {
                self.stage = waiting(why);
                None
            }
            (_, None) => {
                self.stage = Stage::Starting;
                Some(UpdateCommand::StartSetup)
            }
        }
    }

    /// The buttons moved when another kind of card shows.
    fn note_change(&mut self, before: Option<CardShown>, now: Instant) {
        let kind = |card: Option<CardShown>| card.map(|card| std::mem::discriminant(&card));
        if kind(before) != kind(self.card(now)) {
            self.changed = Some(now);
        }
    }
}

/// The card says what it waits for, once.
fn waiting(why: UpdateWait) -> Stage {
    Stage::Waiting { why, said: Said::NotYet }
}
