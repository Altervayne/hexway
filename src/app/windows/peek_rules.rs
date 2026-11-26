//! When a preview's card peeks its window, apart from any window: the pointer
//! rests 500 ms on a card before its window peeks; once one peeks, moving to
//! another card peeks that one at once, across the gaps between cards;
//! leaving the surface, or any other pointer event, ends the peek. A card whose window would not peek (it is
//! minimized, or peeking is off) is not asked again until the pointer comes
//! back to it. The peek itself is a `Peeker`'s, so the rules run here on a
//! fake one; whatever drops the hover ends its peek.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::app::status::TimerAsk;
use crate::platform::{ForeignWindow, WindowHandle};

/// How long the pointer rests on a card before its window peeks.
pub(in crate::app) const PEEK_REST: Duration = Duration::from_millis(500);

/// What peeks a window and ends a peek.
pub(in crate::app) trait Peeker {
    /// Peek `window`, keeping `above` over the faded windows, in place of
    /// any peek up. False when it did not, and then no peek is up.
    fn peek(&mut self, window: ForeignWindow, above: WindowHandle) -> bool;
    /// End the peek up, if any.
    fn end(&mut self);
}

/// What one hover asks: of the rest's timer, and a card to peek now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct PeekStep {
    pub(in crate::app) timer: TimerAsk,
    pub(in crate::app) peek: Option<u64>,
}

/// The hover over a preview's cards and the peek it holds, by window id.
#[derive(Default)]
pub(in crate::app) struct PeekHover<P: Peeker> {
    peeker: P,
    /// The card whose rest is being waited out.
    resting: Option<u64>,
    /// The card whose window peeks.
    peeking: Option<u64>,
    /// The card whose window would not peek, while the pointer stays on it.
    declined: Option<u64>,
}

/// Where a pointer event left the pointer, as the peek sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PeekOver {
    /// On the card of this window.
    Card(u64),
    /// On the surface between cards, or in its padding.
    Gap,
    /// Off the surface, or any event but a move.
    Away,
}

impl<P: Peeker> PeekHover<P> {
    /// The pointer moved to `over`, or did anything else (`Away`). A gap
    /// keeps a peek up, so the next card switches to it at once, but ends a
    /// wait.
    pub(in crate::app) fn hover(&mut self, over: PeekOver) -> PeekStep {
        let step = |timer, peek| PeekStep { timer, peek };
        if self.declined.is_some_and(|declined| over != PeekOver::Card(declined)) {
            self.declined = None;
        }
        match (self.peeking, over) {
            (_, PeekOver::Away) => {
                self.end();
                step(TimerAsk::Stop, None)
            }
            (_, PeekOver::Gap) => {
                self.resting = None;
                step(TimerAsk::Stop, None)
            }
            (Some(peeking), PeekOver::Card(card)) if peeking == card => step(TimerAsk::Keep, None),
            (Some(_), PeekOver::Card(card)) => step(TimerAsk::Stop, Some(card)),
            (None, PeekOver::Card(card)) if self.resting == Some(card) || self.declined == Some(card) => {
                step(TimerAsk::Keep, None)
            }
            (None, PeekOver::Card(card)) => {
                self.resting = Some(card);
                step(TimerAsk::Start(PEEK_REST), None)
            }
        }
    }

    /// The rest ran out: the card to peek, if the pointer is still on one.
    pub(in crate::app) fn rested(&mut self) -> Option<u64> {
        self.resting.take()
    }

    /// Peek the window of `card`, `window` while it is still the window the
    /// card showed; with none, any peek ends.
    pub(in crate::app) fn show(&mut self, card: u64, window: Option<ForeignWindow>, above: WindowHandle) {
        self.resting = None;
        match window {
            Some(window) if self.peeker.peek(window, above) => self.peeking = Some(card),
            Some(_) => {
                self.peeking = None;
                self.declined = Some(card);
            }
            None => self.end(),
        }
    }

    /// The card whose window peeks now.
    pub(in crate::app) fn peeking(&self) -> Option<u64> {
        self.peeking
    }

    /// End the wait and any peek.
    pub(in crate::app) fn end(&mut self) {
        self.resting = None;
        if self.peeking.take().is_some() {
            self.peeker.end();
        }
    }
}

impl<P: Peeker> Drop for PeekHover<P> {
    fn drop(&mut self) {
        self.end();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::PeekOver::{Away, Card, Gap};
    use super::{PEEK_REST, PeekHover, PeekStep, Peeker};
    use crate::app::status::TimerAsk;
    use crate::platform::{ForeignWindow, WindowHandle};

    type Calls = Rc<RefCell<Vec<String>>>;

    /// A peeker that writes down what it was asked, and refuses `refuses`.
    #[derive(Default)]
    struct FakePeeker {
        calls: Calls,
        refuses: Option<isize>,
    }

    impl Peeker for FakePeeker {
        fn peek(&mut self, window: ForeignWindow, _above: WindowHandle) -> bool {
            let refused = self.refuses == Some(window.bits());
            let note = if refused { " refused" } else { "" };
            self.calls.borrow_mut().push(format!("peek {}{note}", window.bits()));
            !refused
        }

        fn end(&mut self) {
            self.calls.borrow_mut().push("end".to_owned());
        }
    }

    fn hover() -> (PeekHover<FakePeeker>, Calls) {
        let hover = PeekHover::<FakePeeker>::default();
        let calls = hover.peeker.calls.clone();
        (hover, calls)
    }

    fn window(card: u64) -> Option<ForeignWindow> {
        Some(ForeignWindow::for_test(card as isize, 7))
    }

    fn above() -> WindowHandle {
        WindowHandle::for_test(0x70)
    }

    fn peek_after_rest(hover: &mut PeekHover<FakePeeker>, card: u64) {
        assert_eq!(hover.hover(Card(card)), PeekStep { timer: TimerAsk::Start(PEEK_REST), peek: None });
        let rested = hover.rested().expect("the rest ran out on the card");
        hover.show(rested, window(rested), above());
    }

    #[test]
    fn a_card_peeks_only_once_the_rest_runs_out() {
        let (mut hover, calls) = hover();
        assert_eq!(hover.hover(Card(1)).timer, TimerAsk::Start(PEEK_REST));
        let again = hover.hover(Card(1));
        assert_eq!(again, PeekStep { timer: TimerAsk::Keep, peek: None }, "a move on the same card keeps the wait");
        assert!(calls.borrow().is_empty(), "nothing peeks before the rest");
        assert_eq!(hover.rested(), Some(1));
        hover.show(1, window(1), above());
        assert_eq!(hover.peeking(), Some(1));
        assert_eq!(*calls.borrow(), ["peek 1"]);
    }

    #[test]
    fn moving_to_another_card_before_a_peek_starts_its_own_rest() {
        let (mut hover, _) = hover();
        hover.hover(Card(1));
        assert_eq!(hover.hover(Card(2)).timer, TimerAsk::Start(PEEK_REST), "the rest starts over");
        assert_eq!(hover.rested(), Some(2));
        assert_eq!(hover.rested(), None, "one rest, one peek");
    }

    #[test]
    fn while_peeking_another_card_peeks_at_once_without_ending_first() {
        let (mut hover, calls) = hover();
        peek_after_rest(&mut hover, 1);
        assert_eq!(hover.hover(Card(1)), PeekStep { timer: TimerAsk::Keep, peek: None });
        assert_eq!(hover.hover(Card(2)), PeekStep { timer: TimerAsk::Stop, peek: Some(2) });
        hover.show(2, window(2), above());
        assert_eq!(hover.peeking(), Some(2));
        assert_eq!(*calls.borrow(), ["peek 1", "peek 2"]);
    }

    #[test]
    fn crossing_the_gap_between_cards_keeps_the_peek_and_switches_at_once() {
        let (mut hover, calls) = hover();
        peek_after_rest(&mut hover, 1);
        assert_eq!(hover.hover(Gap), PeekStep { timer: TimerAsk::Stop, peek: None });
        assert_eq!(hover.peeking(), Some(1), "the gap keeps the desktop faded");
        assert_eq!(hover.hover(Card(2)), PeekStep { timer: TimerAsk::Stop, peek: Some(2) }, "no second rest");
        hover.show(2, window(2), above());
        assert_eq!(*calls.borrow(), ["peek 1", "peek 2"]);
    }

    #[test]
    fn a_gap_ends_a_wait_before_any_peek() {
        let (mut hover, calls) = hover();
        hover.hover(Card(1));
        hover.hover(Gap);
        assert_eq!(hover.rested(), None);
        assert_eq!(hover.hover(Card(1)).timer, TimerAsk::Start(PEEK_REST));
        assert!(calls.borrow().is_empty());
    }

    #[test]
    fn leaving_the_cards_ends_the_wait_and_the_peek() {
        let (mut hover, calls) = hover();
        hover.hover(Card(1));
        assert_eq!(hover.hover(Away).timer, TimerAsk::Stop);
        assert_eq!(hover.rested(), None, "no peek after leaving mid-rest");
        peek_after_rest(&mut hover, 1);
        assert_eq!(hover.hover(Away), PeekStep { timer: TimerAsk::Stop, peek: None });
        assert_eq!(hover.peeking(), None);
        assert_eq!(*calls.borrow(), ["peek 1", "end"]);
    }

    #[test]
    fn every_end_path_brings_the_windows_back_exactly_once() {
        // A click, a key, the surface closing, a render recovery or a quit.
        let (mut hover, calls) = hover();
        peek_after_rest(&mut hover, 1);
        hover.end();
        hover.end();
        assert_eq!(*calls.borrow(), ["peek 1", "end"], "a second end asks nothing");
        // The window closing: it is no longer the card's window.
        peek_after_rest(&mut hover, 2);
        hover.show(2, None, above());
        assert_eq!(hover.peeking(), None);
        assert_eq!(*calls.borrow(), ["peek 1", "end", "peek 2", "end"]);
        // A wait ended by a close peeks nothing when its timer still fires.
        hover.hover(Card(3));
        hover.end();
        assert_eq!(hover.rested(), None);
    }

    #[test]
    fn dropping_the_hover_ends_its_peek() {
        let (mut hover, calls) = hover();
        peek_after_rest(&mut hover, 1);
        drop(hover);
        assert_eq!(*calls.borrow(), ["peek 1", "end"]);
        let (idle, calls) = self::hover();
        drop(idle);
        assert!(calls.borrow().is_empty(), "no peek, no end");
    }

    #[test]
    fn a_declined_card_is_not_asked_again_until_the_pointer_comes_back() {
        let (mut hover, calls) = hover();
        hover.peeker.refuses = Some(1);
        peek_after_rest(&mut hover, 1);
        assert_eq!(hover.peeking(), None);
        assert_eq!(hover.hover(Card(1)).timer, TimerAsk::Keep, "no new wait on the same card");
        assert_eq!(hover.rested(), None);
        assert_eq!(hover.hover(Gap).timer, TimerAsk::Stop);
        assert_eq!(hover.hover(Card(1)).timer, TimerAsk::Start(PEEK_REST), "back on it, it waits again");
        assert_eq!(*calls.borrow(), ["peek 1 refused"]);
    }

    #[test]
    fn a_declined_switch_leaves_no_peek_and_ends_none_twice() {
        let (mut hover, calls) = hover();
        hover.peeker.refuses = Some(2);
        peek_after_rest(&mut hover, 1);
        assert_eq!(hover.hover(Card(2)).peek, Some(2));
        hover.show(2, window(2), above());
        assert_eq!(hover.peeking(), None, "the peeker ended its own peek");
        hover.end();
        assert_eq!(*calls.borrow(), ["peek 1", "peek 2 refused"]);
    }
}
