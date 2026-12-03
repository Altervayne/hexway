//! One border strip of a recording's chrome, and whether the strips and the
//! bar are all on screen. A strip over the area whose window Windows did
//! not leave out of captures is withheld: it is never shown, and never
//! waited for.

// -- Crate Imports --
use super::chrome_windows::ChromeWindow;
use super::run::ChromeHealth;
use crate::screen_tools::strip_withheld;
use crate::ui::StripSide;

/// One border strip: its window, its side, and the look it last drew.
pub(super) struct Strip {
    pub(super) window: ChromeWindow,
    pub(super) side: StripSide,
    /// Whether it lies over the area, and whether captures leave its window
    /// out.
    pub(super) inside: bool,
    pub(super) excluded: bool,
    /// Whether it last drew paused; none until a draw took.
    pub(super) look: Option<bool>,
}

impl Strip {
    /// Whether it is never shown, for captures would hold it.
    pub(super) fn withheld(&self) -> bool {
        strip_withheld(self.inside, self.excluded)
    }
}

/// Whether the strips and the bar are all on screen, each strip given as
/// whether it is withheld and whether it is on screen: a withheld one is
/// never waited for.
pub(super) fn health_of(strips: impl IntoIterator<Item = (bool, bool)>, bar_on_screen: bool) -> ChromeHealth {
    match strips.into_iter().all(|(withheld, on_screen)| withheld || on_screen) && bar_on_screen {
        true => ChromeHealth::Shown,
        false => ChromeHealth::Lost,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ChromeHealth, health_of};

    #[test]
    fn the_chrome_is_shown_when_every_strip_that_may_show_and_the_bar_are_on_screen() {
        let shown = [(false, true); 4];
        assert_eq!(health_of(shown, true), ChromeHealth::Shown);
        assert_eq!(health_of(shown, false), ChromeHealth::Lost, "the bar is waited for");
        let one_missing = [(false, true), (false, false), (false, true), (false, true)];
        assert_eq!(health_of(one_missing, true), ChromeHealth::Lost, "a strip that may show is waited for");
    }

    #[test]
    fn a_withheld_strip_is_never_waited_for() {
        let refused = [(true, false); 4];
        assert_eq!(health_of(refused, true), ChromeHealth::Shown);
        let mixed = [(true, false), (false, true), (false, true), (false, false)];
        assert_eq!(health_of(mixed, true), ChromeHealth::Lost, "the others still count");
    }
}
