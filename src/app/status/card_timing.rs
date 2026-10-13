//! When the hover card shows and goes, on an injected clock: the first card
//! after the pointer rests 400 ms on an element that carries one; while a
//! card shows, or within 150 ms of one going, another element's card swaps
//! in at once; a card goes 150 ms after the pointer leaves, at once on a
//! press or while something held is open. Each step says what to show,
//! whether to hide, and what to do with the one timer. What is held: Start,
//! a menu, a drag, a lost render device, and a status panel, but for a card
//! over the tray's own face, which is the only way to read a hidden icon's
//! tip.

// -- Std Imports --
use std::time::Duration;

/// The rest before the first card, and how long a card stays once the
/// pointer has left, which is also how long a swap stays instant after one
/// went.
pub(in crate::app) const FIRST_REST: Duration = Duration::from_millis(400);
pub(in crate::app) const HIDE_AFTER: Duration = Duration::from_millis(150);

/// What a step asks of the card's one timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum TimerAsk {
    Keep,
    Stop,
    Start(Duration),
}

/// What one step asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct CardStep<Target> {
    pub(in crate::app) show: Option<Target>,
    pub(in crate::app) hide: bool,
    pub(in crate::app) timer: TimerAsk,
}

impl<Target> CardStep<Target> {
    fn keep() -> CardStep<Target> {
        CardStep { show: None, hide: false, timer: TimerAsk::Keep }
    }

    fn timer(timer: TimerAsk) -> CardStep<Target> {
        CardStep { show: None, hide: false, timer }
    }

    fn show(target: Target) -> CardStep<Target> {
        CardStep { show: Some(target), hide: false, timer: TimerAsk::Stop }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase<Target> {
    Idle,
    /// Resting on an element, before its first card.
    Waiting(Target),
    Shown(Target),
    /// The pointer left a shown card's element.
    Leaving(Target),
    /// A card went at this time.
    Gone(Duration),
}

/// The card's timing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct CardTiming<Target> {
    phase: Phase<Target>,
}

impl<Target> Default for CardTiming<Target> {
    fn default() -> CardTiming<Target> {
        CardTiming { phase: Phase::Idle }
    }
}

impl<Target: Copy + PartialEq> CardTiming<Target> {
    /// The pointer is over `over`, or over no element with a card, at `now`.
    pub(in crate::app) fn hover(&mut self, over: Option<Target>, now: Duration) -> CardStep<Target> {
        let (next, step) = match (self.phase, over) {
            (Phase::Idle, None) => (Phase::Idle, CardStep::keep()),
            (Phase::Idle, Some(target)) => (Phase::Waiting(target), CardStep::timer(TimerAsk::Start(FIRST_REST))),
            (Phase::Waiting(waiting), Some(target)) if waiting == target => (self.phase, CardStep::keep()),
            (Phase::Waiting(_), Some(target)) => (Phase::Waiting(target), CardStep::timer(TimerAsk::Start(FIRST_REST))),
            (Phase::Waiting(_), None) => (Phase::Idle, CardStep::timer(TimerAsk::Stop)),
            (Phase::Shown(shown), Some(target)) if shown == target => (self.phase, CardStep::keep()),
            (Phase::Shown(_) | Phase::Leaving(_), Some(target)) => (Phase::Shown(target), CardStep::show(target)),
            (Phase::Shown(shown), None) => (Phase::Leaving(shown), CardStep::timer(TimerAsk::Start(HIDE_AFTER))),
            (Phase::Leaving(_), None) => (self.phase, CardStep::keep()),
            (Phase::Gone(at), Some(target)) if now.saturating_sub(at) < HIDE_AFTER => {
                (Phase::Shown(target), CardStep::show(target))
            }
            (Phase::Gone(_), Some(target)) => (Phase::Waiting(target), CardStep::timer(TimerAsk::Start(FIRST_REST))),
            (Phase::Gone(_), None) => (self.phase, CardStep::keep()),
        };
        self.phase = next;
        step
    }

    /// The timer fired at `now`; while `busy` (Start, a menu, a panel or a
    /// drag is up) no card shows and any card goes.
    pub(in crate::app) fn timer(&mut self, now: Duration, busy: bool) -> CardStep<Target> {
        if busy {
            return self.cancel();
        }
        match self.phase {
            Phase::Waiting(target) => {
                self.phase = Phase::Shown(target);
                CardStep::show(target)
            }
            Phase::Leaving(_) => {
                self.phase = Phase::Gone(now);
                CardStep { show: None, hide: true, timer: TimerAsk::Stop }
            }
            Phase::Idle | Phase::Shown(_) | Phase::Gone(_) => CardStep::timer(TimerAsk::Stop),
        }
    }

    /// A press, or something held opened: any card goes at once, and the
    /// next one rests first.
    pub(in crate::app) fn cancel(&mut self) -> CardStep<Target> {
        let showing = matches!(self.phase, Phase::Shown(_) | Phase::Leaving(_));
        self.phase = Phase::Idle;
        CardStep { show: None, hide: showing, timer: TimerAsk::Stop }
    }

    /// The element the pointer rests on before its first card, or whose
    /// card shows: the one a tick is about.
    pub(in crate::app) fn current(&self) -> Option<Target> {
        match self.phase {
            Phase::Waiting(target) | Phase::Shown(target) | Phase::Leaving(target) => Some(target),
            Phase::Idle | Phase::Gone(_) => None,
        }
    }

    /// The card showing now, if one is.
    pub(in crate::app) fn shown(&self) -> Option<Target> {
        match self.phase {
            Phase::Shown(target) | Phase::Leaving(target) => Some(target),
            Phase::Idle | Phase::Waiting(_) | Phase::Gone(_) => None,
        }
    }
}

/// What is up when a card would show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct CardBlockers {
    pub(in crate::app) start: bool,
    pub(in crate::app) menu: bool,
    /// A status panel is open: `Some(true)` when it is the tray's face.
    pub(in crate::app) panel: Option<bool>,
    pub(in crate::app) drag: bool,
    pub(in crate::app) device_lost: bool,
}

impl CardBlockers {
    /// Whether no card may show for an element of a bar, or of the tray's
    /// face when `on_face`: a face's card shows only over that open face, a
    /// bar's never over any panel.
    pub(in crate::app) fn block(self, on_face: bool) -> bool {
        let panel = match self.panel {
            None => on_face,
            Some(tray_face) => !(on_face && tray_face),
        };
        self.start || self.menu || self.drag || self.device_lost || panel
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CardBlockers, CardStep, CardTiming, FIRST_REST, HIDE_AFTER, TimerAsk};
    use std::time::Duration;

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn the_first_card_rests_four_hundred_milliseconds() {
        let mut timing = CardTiming::default();
        assert_eq!(timing.hover(Some(1), at(0)).timer, TimerAsk::Start(FIRST_REST));
        assert_eq!(timing.hover(Some(1), at(100)), CardStep { show: None, hide: false, timer: TimerAsk::Keep });
        assert_eq!(timing.shown(), None);
        assert_eq!(timing.timer(at(400), false).show, Some(1));
        assert_eq!(timing.shown(), Some(1));
    }

    #[test]
    fn a_rest_that_ends_while_something_is_held_shows_nothing() {
        let mut timing = CardTiming::default();
        timing.hover(Some(1), at(0));
        let held = timing.timer(at(400), true);
        assert_eq!((held.show, held.hide, held.timer), (None, false, TimerAsk::Stop));
        assert_eq!(timing.shown(), None);
        assert_eq!(timing.hover(Some(1), at(500)).timer, TimerAsk::Start(FIRST_REST), "the next card rests again");
        timing.timer(at(900), false);
        timing.hover(None, at(950));
        let gone = timing.timer(at(1100), true);
        assert!(gone.hide && gone.show.is_none(), "a card leaving while something opens goes at once");
    }

    #[test]
    fn moving_on_before_the_rest_starts_it_again_and_leaving_drops_it() {
        let mut timing = CardTiming::default();
        timing.hover(Some(1), at(0));
        assert_eq!(timing.hover(Some(2), at(300)).timer, TimerAsk::Start(FIRST_REST));
        assert_eq!(timing.timer(at(700), false).show, Some(2));
        let mut left = CardTiming::default();
        left.hover(Some(1), at(0));
        assert_eq!(left.hover(None, at(100)).timer, TimerAsk::Stop);
        assert_eq!(left.timer(at(400), false).show, None, "a stale tick shows nothing");
    }

    #[test]
    fn a_shown_card_swaps_at_once_and_goes_a_hundred_and_fifty_after_leaving() {
        let mut timing = CardTiming::default();
        timing.hover(Some(1), at(0));
        timing.timer(at(400), false);
        assert_eq!(timing.hover(Some(2), at(500)).show, Some(2), "a swap is instant");
        assert_eq!(timing.hover(None, at(600)).timer, TimerAsk::Start(HIDE_AFTER));
        assert_eq!(timing.shown(), Some(2), "it stays while it waits");
        let back = timing.hover(Some(2), at(650));
        assert_eq!((back.show, back.timer), (Some(2), TimerAsk::Stop), "coming back keeps it");
        timing.hover(None, at(700));
        let gone = timing.timer(at(850), false);
        assert!(gone.hide && gone.show.is_none());
        assert_eq!(timing.shown(), None);
    }

    #[test]
    fn within_a_hundred_and_fifty_of_going_another_card_swaps_in_and_later_it_rests_again() {
        let mut timing = CardTiming::default();
        timing.hover(Some(1), at(0));
        timing.timer(at(400), false);
        timing.hover(None, at(500));
        timing.timer(at(650), false);
        assert_eq!(timing.hover(Some(3), at(799)).show, Some(3), "149 ms after it went");
        let mut late = CardTiming::default();
        late.hover(Some(1), at(0));
        late.timer(at(400), false);
        late.hover(None, at(500));
        late.timer(at(650), false);
        let rest = late.hover(Some(3), at(800));
        assert_eq!((rest.show, rest.timer), (None, TimerAsk::Start(FIRST_REST)), "150 ms after it went");
    }

    #[test]
    fn a_press_hides_at_once_and_the_next_card_rests_first() {
        let mut timing = CardTiming::default();
        timing.hover(Some(1), at(0));
        timing.timer(at(400), false);
        let pressed = timing.cancel();
        assert!(pressed.hide && pressed.timer == TimerAsk::Stop);
        assert_eq!(timing.hover(Some(1), at(410)).timer, TimerAsk::Start(FIRST_REST));
        let mut waiting = CardTiming::default();
        waiting.hover(Some(1), at(0));
        assert!(!waiting.cancel().hide, "nothing showed, nothing hides");
    }

    #[test]
    fn the_current_element_is_the_one_resting_or_shown_and_none_once_gone() {
        let mut timing = CardTiming::default();
        assert_eq!(timing.current(), None);
        timing.hover(Some(4), at(0));
        assert_eq!((timing.current(), timing.shown()), (Some(4), None), "resting");
        timing.timer(at(400), false);
        assert_eq!(timing.current(), Some(4));
        timing.hover(None, at(500));
        assert_eq!(timing.current(), Some(4), "leaving");
        timing.timer(at(650), false);
        assert_eq!(timing.current(), None, "gone");
    }

    #[test]
    fn a_face_card_shows_only_over_the_open_tray_face_and_a_bar_card_over_no_panel() {
        let clear = CardBlockers::default();
        assert!(!clear.block(false), "a bar's card with nothing up");
        assert!(clear.block(true), "no face open, no face card");
        let tray_face = CardBlockers { panel: Some(true), ..CardBlockers::default() };
        assert!(!tray_face.block(true), "over the tray's own face");
        assert!(tray_face.block(false), "a bar's card never over a panel");
        let calendar = CardBlockers { panel: Some(false), ..CardBlockers::default() };
        assert!(calendar.block(true) && calendar.block(false));
        for held in [
            CardBlockers { start: true, ..tray_face },
            CardBlockers { menu: true, ..tray_face },
            CardBlockers { drag: true, ..tray_face },
            CardBlockers { device_lost: true, ..tray_face },
        ] {
            assert!(held.block(true) && held.block(false), "{held:?}");
        }
    }
}
