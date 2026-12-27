//! A rest at the edge of a bar that is away, pure over the clock. It begins on
//! the edge's own rows and then runs by the clock alone while the pointer
//! stays within `REST_BAND` of them, however it moves there: a hand is never
//! quite still. The pointer is looked at while it lasts, and only looked at:
//! past the rows it stays with what lies beneath. When the wait is over with
//! the pointer still running along the edge, on its way elsewhere, the bar
//! comes once it slows.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::render::LogicalPoint;

/// How far from the edge's rows, in DIPs, a rest goes on: more than a hand
/// trembles, and less than the way to the middle of a taskbar or of a window's
/// own status bar.
pub(super) const REST_BAND: f32 = 12.0;
/// A rest in a caption corner, where maximized windows keep their buttons.
pub(super) const CORNER_REST: Duration = Duration::from_secs(1);
/// How often a pointer that rests is looked at.
pub(super) const LOOK: Duration = Duration::from_millis(50);
/// From how many DIPs a second on the pointer is on its way elsewhere.
const PASSING: f32 = 1000.0;
/// The shortest time a speed is read over: a tremble is fast, but goes nowhere.
const SPEED_SPAN: Duration = Duration::from_millis(25);

/// Where the pointer was, and when.
type Sample = (Instant, LogicalPoint);

/// One rest under way.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rest {
    due: Instant,
    /// Whether it was in a caption corner, which lengthens it once.
    cornered: bool,
    /// Whether a file dragged from another app rests, its button held.
    of_file: bool,
    /// The last look and the one before.
    last: Sample,
    before: Sample,
}

impl Rest {
    /// The pointer came on the edge's rows, `at` in the bar's DIPs, where a
    /// rest lasts `whole`.
    pub(super) fn new(now: Instant, at: LogicalPoint, whole: Duration) -> Rest {
        Rest { due: now + whole, cornered: false, of_file: false, last: (now, at), before: (now, at) }
    }

    /// The same for a file dragged there.
    pub(super) fn of_file(now: Instant, at: LogicalPoint, whole: Duration) -> Rest {
        Rest { of_file: true, ..Rest::new(now, at, whole) }
    }

    pub(super) fn is_of_file(&self) -> bool {
        self.of_file
    }

    /// Where the pointer was last seen, in the bar's DIPs.
    pub(super) fn at(&self) -> LogicalPoint {
        self.last.1
    }

    /// The pointer is in a caption corner at `now`: from the first time on the
    /// rest lasts a corner's whole wait, and leaving the corner takes nothing
    /// off it.
    pub(super) fn enters_corner(&mut self, now: Instant) {
        if !self.cornered {
            self.cornered = true;
            self.due = self.due.max(now + CORNER_REST);
        }
    }

    /// Whether the buttons end it: a pointer's rest by one that is `held` or
    /// was `pressed` since the last look, a file's by the drop, which is known
    /// by the release where the file is no longer `over` the bar.
    pub(super) fn ends_with(&self, (held, pressed): (bool, bool), over: bool) -> bool {
        if self.of_file { !over && !held } else { pressed }
    }

    /// When to look next.
    pub(super) fn next_look(&self, now: Instant) -> Duration {
        self.due.saturating_duration_since(now).min(LOOK)
    }

    /// The pointer is `at` a point of the band at `now`. Returns when to look
    /// again, or `None` once it rested long enough.
    pub(super) fn look(&mut self, now: Instant, at: LogicalPoint) -> Option<Duration> {
        let passes = self.passes(now, at);
        (self.before, self.last) = (self.last, (now, at));
        if now < self.due {
            return Some(self.next_look(now));
        }
        passes.then_some(LOOK)
    }

    fn passes(&self, now: Instant, at: LogicalPoint) -> bool {
        let recent = now.saturating_duration_since(self.last.0) < SPEED_SPAN;
        let (since, from) = if recent { self.before } else { self.last };
        let span = now.saturating_duration_since(since).max(SPEED_SPAN);
        (at.x - from.x).hypot(at.y - from.y) > PASSING * span.as_secs_f32()
    }
}
