//! Which press and release open, switch or close a status panel. Bars never
//! take activation, so a press on a bar never deactivates the panel: the
//! bar's press decides. A press on the element that opened the open panel
//! closes it at once and owns its release, so that release is swallowed
//! wherever it lands and can never open the panel again. A press on another
//! status element hides the panel's content but keeps its window and the
//! focus; a release on that same element shows its panel in place, a release
//! anywhere else closes. Any other press on a bar closes the panel. A press
//! owns one release at most, a swallow or a switch, never both, and a press
//! whose release was lost (the capture taken away) owns nothing after it.

/// What a press on a bar does to the status panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum PressEffect {
    Nothing,
    /// Close the panel, the focus going back.
    Close,
    /// Hide the panel's content, keeping its window and the focus, until the
    /// release.
    HideForSwitch,
}

/// What a release on a bar does to the status panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ReleaseEffect {
    /// Nothing for the panel: the release goes on as any other.
    Nothing,
    /// The press closed the panel; its release does nothing at all.
    Swallow,
    /// Open the element's panel.
    Open,
    /// Show the element's panel in the window already held.
    OpenInPlace,
    /// Close the window held for a switch, the focus going back.
    Close,
}

/// What the last press left for its release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owed<Bar, Kind> {
    Nothing,
    /// The press on this bar closed the panel: its release is swallowed.
    Swallow(Bar),
    /// The press switched to this element: its release shows it or closes.
    Switch((Bar, Kind)),
}

/// The toggle between a bar's status elements and the panel, `Bar` naming a
/// bar and `Kind` a status element on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct PanelToggle<Bar: Copy + PartialEq, Kind: Copy + PartialEq> {
    /// The element whose panel is open.
    open: Option<(Bar, Kind)>,
    owed: Owed<Bar, Kind>,
}

impl<Bar: Copy + PartialEq, Kind: Copy + PartialEq> Default for PanelToggle<Bar, Kind> {
    fn default() -> Self {
        PanelToggle {
            open: None,
            owed: Owed::Nothing,
        }
    }
}

impl<Bar: Copy + PartialEq, Kind: Copy + PartialEq> PanelToggle<Bar, Kind> {
    /// A panel opened for `element`.
    pub(in crate::app) fn opened(&mut self, element: (Bar, Kind)) {
        self.open = Some(element);
        if matches!(self.owed, Owed::Switch(_)) {
            self.owed = Owed::Nothing;
        }
    }

    /// The panel closed by some other way: Esc, a click away, its bar gone.
    pub(in crate::app) fn closed(&mut self) {
        self.open = None;
        if matches!(self.owed, Owed::Switch(_)) {
            self.owed = Owed::Nothing;
        }
    }

    /// A press on `bar`, on the status element `kind` when it landed on one.
    pub(in crate::app) fn on_press(&mut self, bar: Bar, kind: Option<Kind>) -> PressEffect {
        self.owed = Owed::Nothing;
        let Some(open) = self.open else {
            return PressEffect::Nothing;
        };
        match kind {
            Some(kind) if open == (bar, kind) => {
                self.open = None;
                self.owed = Owed::Swallow(bar);
                PressEffect::Close
            }
            Some(kind) => {
                self.open = None;
                self.owed = Owed::Switch((bar, kind));
                PressEffect::HideForSwitch
            }
            None => {
                self.open = None;
                PressEffect::Close
            }
        }
    }

    /// A release on `bar`: `clicked` names the status element when the
    /// press and the release made a click on it.
    pub(in crate::app) fn on_release(&mut self, bar: Bar, clicked: Option<Kind>) -> ReleaseEffect {
        match std::mem::replace(&mut self.owed, Owed::Nothing) {
            Owed::Swallow(pressed) if pressed == bar => ReleaseEffect::Swallow,
            Owed::Switch(target) => match clicked {
                Some(kind) if target == (bar, kind) => ReleaseEffect::OpenInPlace,
                _ => ReleaseEffect::Close,
            },
            Owed::Swallow(_) | Owed::Nothing => match clicked {
                Some(_) => ReleaseEffect::Open,
                None => ReleaseEffect::Nothing,
            },
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PanelToggle, PressEffect, ReleaseEffect};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Kind {
        Clock,
        QuickSettings,
    }

    const A: u8 = 1;
    const B: u8 = 2;

    #[test]
    fn the_press_that_closes_a_panel_owns_its_release_wherever_it_lands() {
        for (released_on, clicked) in [
            (A, Some(Kind::Clock)),
            (A, Some(Kind::QuickSettings)),
            (A, None),
        ] {
            let mut toggle = PanelToggle::default();
            toggle.opened((A, Kind::Clock));
            assert_eq!(toggle.on_press(A, Some(Kind::Clock)), PressEffect::Close);
            assert_eq!(toggle.on_release(released_on, clicked), ReleaseEffect::Swallow);
            // The release never reopens it, and the next click opens it again.
            assert_eq!(toggle.on_press(A, Some(Kind::Clock)), PressEffect::Nothing);
            assert_eq!(toggle.on_release(A, Some(Kind::Clock)), ReleaseEffect::Open);
        }
    }

    #[test]
    fn a_press_on_another_element_switches_in_place_or_closes_on_a_release_elsewhere() {
        let mut toggle = PanelToggle::default();
        toggle.opened((A, Kind::Clock));
        assert_eq!(toggle.on_press(B, Some(Kind::Clock)), PressEffect::HideForSwitch);
        assert_eq!(toggle.on_release(B, Some(Kind::Clock)), ReleaseEffect::OpenInPlace);
        toggle.opened((B, Kind::Clock));
        assert_eq!(toggle.on_press(B, Some(Kind::QuickSettings)), PressEffect::HideForSwitch);
        assert_eq!(toggle.on_release(B, None), ReleaseEffect::Close);
        toggle.closed();
        assert_eq!(toggle.on_press(B, Some(Kind::QuickSettings)), PressEffect::Nothing);
    }

    #[test]
    fn any_other_press_on_a_bar_closes_and_its_release_goes_on() {
        let mut toggle = PanelToggle::default();
        toggle.opened((A, Kind::Clock));
        assert_eq!(toggle.on_press(B, None), PressEffect::Close);
        assert_eq!(toggle.on_release(B, None), ReleaseEffect::Nothing);
        assert_eq!(toggle.on_release(B, Some(Kind::Clock)), ReleaseEffect::Open);
    }

    #[test]
    fn a_press_whose_release_was_lost_owes_nothing_to_the_next_click() {
        let mut toggle = PanelToggle::default();
        toggle.opened((A, Kind::Clock));
        assert_eq!(toggle.on_press(A, Some(Kind::Clock)), PressEffect::Close);
        // The release never came: the next click on the clock opens it.
        assert_eq!(toggle.on_press(A, Some(Kind::Clock)), PressEffect::Nothing);
        assert_eq!(toggle.on_release(A, Some(Kind::Clock)), ReleaseEffect::Open);
        toggle.opened((A, Kind::Clock));
        assert_eq!(toggle.on_press(B, Some(Kind::Clock)), PressEffect::HideForSwitch);
        toggle.opened((A, Kind::Clock));
        assert_eq!(toggle.on_press(A, Some(Kind::Clock)), PressEffect::Close);
        assert_eq!(toggle.on_release(A, Some(Kind::Clock)), ReleaseEffect::Swallow, "a swallow, not a switch");
    }

    #[test]
    fn a_panel_closed_another_way_forgets_its_element() {
        let mut toggle = PanelToggle::default();
        toggle.opened((A, Kind::Clock));
        toggle.closed();
        assert_eq!(toggle.on_press(A, Some(Kind::Clock)), PressEffect::Nothing);
        assert_eq!(toggle.on_release(A, Some(Kind::Clock)), ReleaseEffect::Open);
    }
}
