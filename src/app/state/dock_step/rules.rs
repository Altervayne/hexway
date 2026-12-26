//! Where the shortcut takes the keyboard: the order of the places, and the
//! screen a first press goes to; and where the front goes once an element was
//! pressed. Pure.

// -- Crate Imports --
use crate::platform::MouseButton;

/// A place the keyboard can be on a screen in dock form, in the order the
/// shortcut steps through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    TopBar,
    Shelf,
    Dock,
}

const PLACES: [Place; 3] = [Place::TopBar, Place::Shelf, Place::Dock];

/// The place after `at`, or the first one, among those `present`; none when
/// the keyboard is on the only one there is.
pub(super) fn next_place(at: Option<Place>, present: impl Fn(Place) -> bool) -> Option<Place> {
    let from = at.map_or(0, |at| at as usize + 1);
    let round = (from..from + PLACES.len()).map(|place| PLACES[place % PLACES.len()]);
    round.filter(|place| Some(*place) != at).find(|place| present(*place))
}

/// What has the front once an element was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrontNow {
    /// The window that holds the keyboard for the bar, still.
    Holder,
    Nobody,
    /// What the press opened, or another window.
    Other,
}

/// What becomes of the stop once an element was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AfterPress {
    /// The keyboard stays on the bar.
    Stay,
    /// The stop ends, the front going back to the window that had it.
    GiveBack,
    /// The stop ends and the front is left alone.
    HandOver,
}

/// What a press of `button` leads to. One that `asked` for another window to
/// come forward is never undone: Windows moves the front after the call, so
/// what has it now says nothing. One that opened nothing gives the front back,
/// or for a menu that is not there keeps the keyboard on the bar.
pub(super) fn after_press(button: MouseButton, asked: bool, front: FrontNow) -> AfterPress {
    match (asked, front) {
        (true, _) | (false, FrontNow::Other) => AfterPress::HandOver,
        (false, FrontNow::Holder) if button != MouseButton::Left => AfterPress::Stay,
        (false, FrontNow::Holder | FrontNow::Nobody) => AfterPress::GiveBack,
    }
}

/// A bar, as the choice of a screen sees it.
#[derive(Clone, Copy)]
pub(super) struct StepBar<'bar> {
    pub(super) device: &'bar str,
    /// It is a part of a screen in dock form.
    pub(super) docked: bool,
    pub(super) main: bool,
    /// A fullscreen app put it aside.
    pub(super) covered: bool,
}

/// The screen the keyboard goes to while the window in front is on the screen
/// `front`: that one when it is in dock form, else the main one, else any.
/// Nothing opens over a fullscreen app: none while one fills the screen
/// `front`, and never a screen another fills.
pub(super) fn step_screen<'bar>(front: Option<&str>, bars: &[StepBar<'bar>]) -> Option<&'bar str> {
    let on_front = |bar: &&StepBar<'_>| front.is_some_and(|front| front.eq_ignore_ascii_case(bar.device));
    if bars.iter().filter(on_front).any(|bar| bar.covered) {
        return None;
    }
    let mut open = bars.iter().filter(|bar| bar.docked && !bar.covered);
    let found = open.clone().find(on_front).or_else(|| open.clone().find(|bar| bar.main)).or_else(|| open.next());
    found.map(|bar| bar.device)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AfterPress, FrontNow, Place, StepBar, after_press, next_place, step_screen};
    use crate::platform::MouseButton;

    #[test]
    fn a_window_asked_forward_is_never_undone_whatever_is_in_front_meanwhile() {
        for button in [MouseButton::Left, MouseButton::Right] {
            for front in [FrontNow::Holder, FrontNow::Nobody, FrontNow::Other] {
                assert_eq!(after_press(button, true, front), AfterPress::HandOver, "{button:?} {front:?}");
            }
            assert_eq!(after_press(button, false, FrontNow::Other), AfterPress::HandOver, "{button:?}: what opened has it");
            assert_eq!(after_press(button, false, FrontNow::Nobody), AfterPress::GiveBack, "{button:?}: never nowhere");
        }
        assert_eq!(after_press(MouseButton::Left, false, FrontNow::Holder), AfterPress::GiveBack, "nothing opened");
        assert_eq!(after_press(MouseButton::Right, false, FrontNow::Holder), AfterPress::Stay, "no menu");
    }

    #[test]
    fn the_places_go_round_and_the_absent_ones_are_passed_over() {
        let steps = |present: &[Place]| {
            let mut at = None;
            [(); 4].map(|()| {
                at = next_place(at, |place| present.contains(&place)).or(at);
                at
            })
        };
        use Place::{Dock, Shelf, TopBar};
        assert_eq!(steps(&[TopBar, Shelf, Dock]), [TopBar, Shelf, Dock, TopBar].map(Some));
        assert_eq!(steps(&[TopBar, Dock]), [TopBar, Dock, TopBar, Dock].map(Some));
        assert_eq!(steps(&[Shelf, Dock]), [Shelf, Dock, Shelf, Dock].map(Some));
        assert_eq!(steps(&[Dock]), [Some(Dock); 4], "the only one keeps it");
        assert_eq!(steps(&[]), [None; 4]);
        assert_eq!(next_place(Some(Dock), |_| false), None);
        assert_eq!(next_place(Some(Shelf), |place| place == TopBar), Some(TopBar), "the dock left meanwhile");
    }

    #[test]
    fn the_screen_in_front_is_the_one_and_a_fullscreen_app_is_left_alone() {
        let bar = |device, docked, main, covered| StepBar { device, docked, main, covered };
        let bars = [bar("A", true, true, false), bar("A", true, true, false), bar("B", true, false, false), bar("C", false, false, false)];
        assert_eq!(step_screen(Some("b"), &bars), Some("B"));
        assert_eq!(step_screen(Some("C"), &bars), Some("A"), "no dock there: the main screen's");
        assert_eq!(step_screen(None, &bars), Some("A"));
        assert_eq!(step_screen(Some("A"), &bars[2..]), Some("B"), "the main screen has none");
        assert_eq!(step_screen(Some("C"), &bars[3..]), None);
        let films = [bar("A", true, true, true), bar("B", true, false, false), bar("C", false, false, true)];
        assert_eq!(step_screen(Some("A"), &films), None);
        assert_eq!(step_screen(Some("C"), &films), None, "a fullscreen app on a screen without a dock too");
        assert_eq!(step_screen(Some("B"), &films), Some("B"));
        assert_eq!(step_screen(Some("D"), &films), Some("B"), "never the covered one");
    }
}
