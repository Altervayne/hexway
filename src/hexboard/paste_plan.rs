//! Whether the keys of a paste may be pressed yet. They go to whatever is in
//! front, so they wait until the item is on the clipboard and the window it
//! was picked for is back in front, and a short time at most: past it the
//! person has gone on to something else. On any doubt nothing is pressed, and
//! the item stays on the clipboard for the person to paste.

// -- Std Imports --
use std::time::Duration;

/// How long after the pick the keys may still be pressed.
pub const PASTE_BOUND: Duration = Duration::from_millis(400);

/// What is in front, as the paste sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    /// The window the item was picked for.
    Target,
    /// Nothing, or a window of Hexway's: the target is still on its way.
    NotYet,
    /// Another program's window, now or at any time since the pick.
    Other,
    /// The window the item was picked for has closed.
    Gone,
}

/// What a look finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasteFacts {
    /// The clipboard's thread said the item is written.
    pub written: bool,
    /// The clipboard still holds it.
    pub holds_item: bool,
    pub front: Front,
    /// The target runs as administrator and would drop the keys unseen.
    pub elevated: bool,
    pub win_held: bool,
    /// The time since the pick.
    pub elapsed: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteStep {
    Wait,
    Inject,
    /// Press nothing: the person is told why.
    Chip(NotPasted),
}

/// Why nothing was pasted. The item is on the clipboard unless said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPasted {
    /// No window of another program was in front at the pick.
    NoTarget,
    TargetGone,
    Elevated,
    /// Another window came in front.
    AnotherWindow,
    /// Another copy has taken the item's place on the clipboard.
    ClipboardChanged,
    WinKeyHeld,
    TooLate,
    NotResponding,
    /// Windows did not take the keys.
    KeysRefused,
}

/// What to do now. An item not written yet is always waited for: how long is
/// the writer's to bound.
pub fn plan_paste(facts: PasteFacts) -> PasteStep {
    let PasteFacts { written, holds_item, front, elevated, win_held, elapsed } = facts;
    match () {
        () if !written => PasteStep::Wait,
        () if !holds_item => PasteStep::Chip(NotPasted::ClipboardChanged),
        () if front == Front::Gone => PasteStep::Chip(NotPasted::TargetGone),
        () if elevated => PasteStep::Chip(NotPasted::Elevated),
        () if front == Front::Other => PasteStep::Chip(NotPasted::AnotherWindow),
        () if elapsed >= PASTE_BOUND && win_held => PasteStep::Chip(NotPasted::WinKeyHeld),
        () if elapsed >= PASTE_BOUND => PasteStep::Chip(NotPasted::TooLate),
        () if front == Front::NotYet || win_held => PasteStep::Wait,
        () => PasteStep::Inject,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Front, NotPasted, PASTE_BOUND, PasteFacts, PasteStep, plan_paste};
    use std::time::Duration;

    const READY: PasteFacts = PasteFacts {
        written: true,
        holds_item: true,
        front: Front::Target,
        elevated: false,
        win_held: false,
        elapsed: Duration::from_millis(399),
    };

    #[test]
    fn every_way_out_has_its_step() {
        let chip = PasteStep::Chip;
        for (facts, step) in [
            (READY, PasteStep::Inject),
            (PasteFacts { written: false, ..READY }, PasteStep::Wait),
            (PasteFacts { front: Front::NotYet, ..READY }, PasteStep::Wait),
            (PasteFacts { win_held: true, ..READY }, PasteStep::Wait),
            (PasteFacts { holds_item: false, ..READY }, chip(NotPasted::ClipboardChanged)),
            (PasteFacts { front: Front::Gone, ..READY }, chip(NotPasted::TargetGone)),
            (PasteFacts { front: Front::Other, ..READY }, chip(NotPasted::AnotherWindow)),
            (PasteFacts { elevated: true, ..READY }, chip(NotPasted::Elevated)),
            (PasteFacts { elapsed: PASTE_BOUND, ..READY }, chip(NotPasted::TooLate)),
            (PasteFacts { elapsed: PASTE_BOUND, win_held: true, ..READY }, chip(NotPasted::WinKeyHeld)),
            (PasteFacts { elapsed: PASTE_BOUND, front: Front::NotYet, ..READY }, chip(NotPasted::TooLate)),
        ] {
            assert_eq!(plan_paste(facts), step, "{facts:?}");
        }
        assert_eq!(PASTE_BOUND, Duration::from_millis(400));
    }

    #[test]
    fn keys_go_only_with_every_condition_met_and_nothing_waits_past_the_bound_once_written() {
        let both = [true, false];
        let mut injected = 0;
        for written in both {
            for holds_item in both {
                for front in [Front::Target, Front::NotYet, Front::Other, Front::Gone] {
                    for elevated in both {
                        for win_held in both {
                            for elapsed in [Duration::ZERO, PASTE_BOUND, Duration::MAX] {
                                let facts = PasteFacts { written, holds_item, front, elevated, win_held, elapsed };
                                let step = plan_paste(facts);
                                injected += usize::from(step == PasteStep::Inject);
                                assert!(step != PasteStep::Inject || facts == PasteFacts { elapsed: Duration::ZERO, ..READY });
                                let waits = step == PasteStep::Wait;
                                assert!(!waits || !written || elapsed < PASTE_BOUND, "{facts:?}");
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(injected, 1);
    }
}
