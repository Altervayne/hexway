//! When a window covers a dock's place, and when that is decided, pure. A
//! window covers it once its visible frame reaches more than 8 DIP into the
//! dock's own rectangle, sideways and down; the dock then stays away until no
//! frame touches that rectangle at all, so a window left at its rim never sends
//! it back and forth. Nothing is decided while a window is dragged or sized by
//! hand: the drop decides. A maximized window counts at once, and each one
//! its own program moves counts once that window has been still for a moment,
//! however long another goes on moving.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::app::windows::tracking_rules::{MOVING_LIMIT, any_moving};
use crate::platform::ScreenRectangle;

/// How far, in DIPs, a window may reach into the dock's place.
pub(super) const CLEAR: f32 = 8.0;
/// How long a window that moves by itself is still before it counts.
pub(super) const STILL: Duration = Duration::from_millis(150);

/// Whether one of `frames` covers `place`, `clear` pixels being let pass for a
/// dock that is there and none for one already `covered`.
pub(super) fn covers(frames: &[ScreenRectangle], place: ScreenRectangle, clear: i32, covered: bool) -> bool {
    let least = if covered { 0 } else { clear };
    frames.iter().any(|frame| {
        let wide = frame.right.min(place.right) - frame.left.max(place.left);
        let deep = frame.bottom.min(place.bottom) - frame.top.max(place.top);
        wide > least && deep > least
    })
}

/// Whether a person drags or sizes a window at `now`: one of `moving`, other
/// programs' (each with when its drag began), or, for `own`, one of Hexway's.
/// `held` reads whether a mouse button is down, asked only when it matters.
pub(super) fn in_hand(moving: &[(isize, Instant)], now: Instant, own: bool, held: impl FnOnce() -> bool) -> bool {
    own || (!moving.is_empty() && any_moving(moving, now, held()))
}

/// What a move of windows, or the end of a wait, asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Verdict {
    /// Look at the windows now.
    pub(super) weigh: bool,
    /// Ask again after this long.
    pub(super) wait: Option<Duration>,
}

/// The windows moving by themselves, each with its last move, until it is
/// still.
#[derive(Clone, Debug, Default)]
pub(super) struct Stillness {
    moves: Vec<(isize, Instant)>,
}

impl Stillness {
    /// `windows` changed place at `now`, each maximized or not, while a person
    /// drags or sizes one `by_hand` or not.
    pub(super) fn moved(&mut self, now: Instant, by_hand: bool, windows: &[(isize, bool)]) -> Verdict {
        if by_hand {
            self.moves.clear();
            return Verdict::default();
        }
        // A wait under way asks for the next one when it ends.
        let waiting = !self.moves.is_empty();
        self.moves.retain(|(window, _)| windows.iter().all(|(moved, _)| moved != window));
        self.moves.extend(windows.iter().filter(|(_, maximized)| !maximized).map(|(window, _)| (*window, now)));
        Verdict {
            weigh: windows.iter().any(|(_, maximized)| *maximized),
            wait: (!waiting && !self.moves.is_empty()).then_some(STILL),
        }
    }

    /// The wait ended at `now`. One no window asked for looks at them again
    /// after a drag whose end may be lost.
    pub(super) fn due(&mut self, now: Instant, by_hand: bool) -> Verdict {
        if by_hand {
            self.moves.clear();
            return Verdict { weigh: false, wait: Some(MOVING_LIMIT) };
        }
        let before = self.moves.len();
        let since = |last: Instant| now.saturating_duration_since(last);
        self.moves.retain(|(_, last)| since(*last) < STILL);
        Verdict {
            weigh: before == 0 || self.moves.len() < before,
            wait: self.moves.iter().map(|(_, last)| STILL - since(*last)).min(),
        }
    }

    fn waits_for(&self, window: isize) -> bool {
        self.moves.iter().any(|(moved, _)| *moved == window)
    }
}

/// Where each window that counts was when it was last still.
#[derive(Default)]
pub(super) struct Counted(Vec<(isize, ScreenRectangle)>);

impl Counted {
    /// The windows last read, each where it counted.
    pub(super) fn standing(&self) -> &[(isize, ScreenRectangle)] {
        &self.0
    }

    /// Where `windows` count now: where `standing` says each is, and one still
    /// moving by itself where it counted before.
    pub(super) fn read(
        &mut self,
        windows: impl IntoIterator<Item = isize>,
        stillness: &Stillness,
        standing: impl Fn(isize) -> Option<ScreenRectangle>,
    ) -> Vec<ScreenRectangle> {
        let last = std::mem::take(&mut self.0);
        let before = |window: isize| {
            last.iter().find(|(counted, _)| *counted == window && stillness.waits_for(window)).map(|(_, frame)| *frame)
        };
        let frames = windows.into_iter().filter_map(|window| {
            let now = standing(window)?;
            Some((window, before(window).unwrap_or(now)))
        });
        self.0 = frames.collect();
        self.0.iter().map(|(_, frame)| *frame).collect()
    }
}
