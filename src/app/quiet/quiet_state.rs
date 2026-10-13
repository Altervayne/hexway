//! Quiet mode's and Focus's state: when each ends, as instants in seconds
//! since 1970 UTC, and the Focus length last chosen. What calms the bar at a
//! moment is worked out from them, Focus first, then Quiet mode, then
//! presenting; an end in the past is simply off. Only the person's act
//! changes the state; a time passing never does.

// -- Crate Imports --
use super::quiet_choice::QuietChoice;
use crate::calendar::ZoneRules;
use crate::config::{FOCUS_LENGTHS, QuietRecord, QuietUntil};

/// The longest a focus session may run, and the furthest Quiet mode's end
/// may lie ahead, in seconds: longer reads as off.
pub(in crate::app) const LONGEST_FOCUS: i64 = 90 * 60;
pub(in crate::app) const FURTHEST_END: i64 = 48 * 60 * 60;
/// The Focus length offered first.
const FIRST_FOCUS_MINUTES: u32 = 25;

/// What calms the bar now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum Calm {
    #[default]
    Off,
    /// Quiet mode, to an instant or until turned off.
    Quiet(QuietUntil),
    /// Quiet mode by itself, while the person presents.
    Presenting,
    /// A focus session, from its start to its end.
    Focus { started: i64, until: i64 },
}

impl Calm {
    pub(in crate::app) fn is_on(self) -> bool {
        self != Calm::Off
    }
}

/// Quiet mode and Focus as the person set them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct QuietState {
    quiet: Option<QuietUntil>,
    focus: Option<(i64, i64)>,
    focus_minutes: u32,
}

impl Default for QuietState {
    fn default() -> QuietState {
        QuietState { quiet: None, focus: None, focus_minutes: FIRST_FOCUS_MINUTES }
    }
}

impl QuietState {
    /// The state `record` keeps, read at `now`: an end already past, an end
    /// more than 48 hours ahead, a session longer than 90 minutes, or one
    /// that starts later or ends more than 90 minutes from now, reads as off.
    pub(in crate::app) fn from_record(record: &QuietRecord, now: i64) -> QuietState {
        let quiet = record.until.filter(|until| match until {
            QuietUntil::At(instant) => *instant > now && *instant - now <= FURTHEST_END,
            QuietUntil::ByHand => true,
        });
        let focus = record
            .focus
            .filter(|(started, until)| {
                *started <= now && *until > now && until - started <= LONGEST_FOCUS && until - now <= LONGEST_FOCUS
            });
        QuietState {
            quiet,
            focus,
            focus_minutes: record.focus_minutes.filter(|minutes| FOCUS_LENGTHS.contains(minutes)).unwrap_or(FIRST_FOCUS_MINUTES),
        }
    }

    /// The record that keeps this state.
    pub(in crate::app) fn record(&self) -> QuietRecord {
        QuietRecord { until: self.quiet, focus: self.focus, focus_minutes: Some(self.focus_minutes) }
    }

    /// What calms the bar at `now`, `presenting` saying whether the person
    /// presents and the setting lets that calm it.
    pub(in crate::app) fn calm(&self, now: i64, presenting: bool) -> Calm {
        if let Some((started, until)) = self.focus.filter(|(_, until)| *until > now) {
            return Calm::Focus { started, until };
        }
        match self.quiet {
            Some(QuietUntil::At(instant)) if instant > now => Calm::Quiet(QuietUntil::At(instant)),
            Some(QuietUntil::ByHand) => Calm::Quiet(QuietUntil::ByHand),
            _ if presenting => Calm::Presenting,
            _ => Calm::Off,
        }
    }

    /// Quiet mode's calm and Focus's at `now`, each apart from the other, as
    /// their own switches show them: Quiet mode, or presenting as the setting
    /// lets it, beside a focus session; and the session alone.
    pub(in crate::app) fn apart(&self, now: i64, presenting: bool) -> (Calm, Calm) {
        let quiet = QuietState { focus: None, ..*self }.calm(now, presenting);
        let focus = self.focus.filter(|(_, until)| *until > now);
        (quiet, focus.map_or(Calm::Off, |(started, until)| Calm::Focus { started, until }))
    }

    /// Whether Quiet mode itself is on at `now`, apart from Focus and
    /// presenting.
    pub(in crate::app) fn quiet_on(&self, now: i64) -> bool {
        match self.quiet {
            Some(QuietUntil::At(instant)) => instant > now,
            Some(QuietUntil::ByHand) => true,
            None => false,
        }
    }

    /// Whether a focus session runs at `now`.
    pub(in crate::app) fn focus_on(&self, now: i64) -> bool {
        self.focus.is_some_and(|(_, until)| until > now)
    }

    /// Turn Quiet mode on for `choice`, from `now`.
    pub(in crate::app) fn quiet_for(&mut self, choice: QuietChoice, now: i64, local: &dyn ZoneRules) {
        self.quiet = Some(choice.end(now, local));
    }

    pub(in crate::app) fn quiet_off(&mut self) {
        self.quiet = None;
    }

    /// Start a focus session of `minutes` at `now`, remembered as the length
    /// last chosen; a length Focus does not offer starts none.
    pub(in crate::app) fn start_focus(&mut self, minutes: u32, now: i64) {
        if !FOCUS_LENGTHS.contains(&minutes) {
            return;
        }
        self.focus_minutes = minutes;
        self.focus = Some((now, now + i64::from(minutes) * 60));
    }

    pub(in crate::app) fn end_focus(&mut self) {
        self.focus = None;
    }

    /// The Focus length last chosen.
    pub(in crate::app) fn focus_minutes(&self) -> u32 {
        self.focus_minutes
    }
}

/// Whole minutes left of a session ending at `until`, at `now`: never under
/// one while it runs.
pub(in crate::app) fn minutes_left(until: i64, now: i64) -> u32 {
    u32::try_from((until - now + 59) / 60).unwrap_or(0).max(1)
}

/// Whole minutes a session from `started` ran when it ended at `ended`,
/// never past its planned end `until` and never under one.
pub(in crate::app) fn minutes_run(started: i64, until: i64, ended: i64) -> u32 {
    u32::try_from((ended.min(until) - started + 30) / 60).unwrap_or(0).max(1)
}
