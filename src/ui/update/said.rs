//! A short-lived line: it stays for a while once it is on screen, longer
//! while the pointer is on it, then goes for good. Off screen its time does
//! not run.

// -- Std Imports --
use std::time::{Duration, Instant};

/// How long it stays, and the look again while the pointer is on it.
const SAID_FOR: Duration = Duration::from_secs(8);
const POINTED_LOOK: Duration = Duration::from_secs(1);

/// How far a short-lived line is: not on screen yet, there until a moment, or
/// gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Said {
    NotYet,
    Until(Instant),
    Gone,
}

impl Said {
    pub(super) fn seen(&mut self, seen: bool, now: Instant) {
        *self = match (*self, seen) {
            (Said::NotYet, true) => Said::Until(now + SAID_FOR),
            (Said::Until(_), false) => Said::NotYet,
            (said, _) => said,
        };
    }

    pub(super) fn tick(&mut self, now: Instant, pointed: bool) {
        if let Said::Until(until) = *self
            && now >= until
        {
            *self = if pointed { Said::Until(now + POINTED_LOOK) } else { Said::Gone };
        }
    }

    pub(super) fn wake(self) -> Option<Instant> {
        match self {
            Said::Until(until) => Some(until),
            Said::NotYet | Said::Gone => None,
        }
    }
}
