//! The pointer on the edge of a dock that is away, pure over the clock. The
//! first word of it takes the edge out of the pointer's way, so every press,
//! turn of the wheel and drag there is the app's beneath from the start; from
//! then on the pointer is looked at, shortly, until it rested long enough or
//! left the band a rest goes on in. A press ends its rest until it has left
//! that band and come back to the edge; the wheel, which no look sees, does not.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::rest::Rest;
use crate::render::LogicalPoint;

/// How often a pointer that pressed is looked at, soon after its last press and later on.
const PRESSED_LOOK: Duration = Duration::from_millis(100);
const LATER_LOOK: Duration = Duration::from_millis(500);
const SOON: Duration = Duration::from_secs(3);

/// The pointer at one look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Seen {
    /// Where it is, in the bar's DIPs: on the edge's rows as it comes, and in
    /// the band around them from then on. `None` anywhere else.
    pub(super) at: Option<LogicalPoint>,
    /// Whether a button is held, or went down since the last look.
    pub(super) pressed: bool,
}

/// What to do after a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EdgeStep {
    /// A rest begins that lasts `whole`; look again after `look`.
    Rest { whole: Duration, look: Duration },
    /// Nothing new; look again after this long.
    Look(Duration),
    /// No rest until the pointer has left; look again after this long.
    Refuse(Duration),
    /// It rested long enough: the dock comes.
    Show,
    /// It left: the edge hears it again.
    Back,
}

#[derive(Clone, Copy, Debug)]
enum Watch {
    Resting(Rest),
    Pressed { last: Instant },
}

/// The edge of one dock: in the pointer's way while nothing is there, and out
/// of it for as long as the pointer is watched.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct EdgeWatch {
    watch: Option<Watch>,
}

impl EdgeWatch {
    /// Whether the edge is out of the pointer's way.
    pub(super) fn is_out(&self) -> bool {
        self.watch.is_some()
    }

    /// The pointer came on the edge at `now`, where a rest lasts `whole`.
    pub(super) fn met(&mut self, now: Instant, seen: Seen, whole: Duration) -> EdgeStep {
        match seen.at {
            None => self.back(),
            Some(_) if seen.pressed => self.pressed(now),
            Some(at) => {
                let rest = Rest::new(now, at, whole);
                self.watch = Some(Watch::Resting(rest));
                EdgeStep::Rest { whole, look: rest.next_look(now) }
            }
        }
    }

    /// A button went down on the edge at `now`.
    pub(super) fn pressed(&mut self, now: Instant) -> EdgeStep {
        self.watch = Some(Watch::Pressed { last: now });
        EdgeStep::Refuse(PRESSED_LOOK)
    }

    /// The pointer as `seen` at `now`, the look asked for being due.
    pub(super) fn look(&mut self, now: Instant, seen: Seen) -> EdgeStep {
        let (Some(watch), Some(at)) = (self.watch, seen.at) else {
            return self.back();
        };
        match watch {
            Watch::Pressed { .. } if seen.pressed => {
                self.watch = Some(Watch::Pressed { last: now });
                EdgeStep::Look(PRESSED_LOOK)
            }
            Watch::Pressed { last } if now.saturating_duration_since(last) < SOON => EdgeStep::Look(PRESSED_LOOK),
            Watch::Pressed { .. } => EdgeStep::Look(LATER_LOOK),
            Watch::Resting(_) if seen.pressed => self.pressed(now),
            Watch::Resting(mut rest) => {
                let next = rest.look(now, at);
                self.watch = next.map(|_| Watch::Resting(rest));
                next.map_or(EdgeStep::Show, EdgeStep::Look)
            }
        }
    }

    fn back(&mut self) -> EdgeStep {
        *self = EdgeWatch::default();
        EdgeStep::Back
    }
}
