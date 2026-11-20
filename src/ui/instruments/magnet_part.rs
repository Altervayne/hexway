//! The snapping magnet as every bar that has one shows it, Hexsnap's and
//! Hexspan's alike: a toggle lit when the gesture under way will snap (the
//! remembered mode, inverted while Ctrl is held), ringed in the accent while
//! Ctrl is held, with its tip. Held keys are read when the bar is drawn, and
//! the overlay draws again as Ctrl goes down or up.

// -- Crate Imports --
use super::instrument_bar::BarPart;
use crate::locale::Catalog;
use crate::screen_tools::effective_snapping;
use crate::ui::copy::magnet_tip;
use crate::ui::glyphs::glyph_instruments::MAGNET;

/// The magnet's state and words for one frame.
pub(in crate::ui) struct MagnetWords {
    tip: String,
    on: bool,
    ring: bool,
}

impl MagnetWords {
    /// The magnet for the `remembered` snapping mode, `control` being whether
    /// Ctrl is held.
    pub(in crate::ui) fn new(remembered: bool, control: bool, catalog: &Catalog) -> MagnetWords {
        MagnetWords { tip: magnet_tip(remembered, control, catalog), on: effective_snapping(remembered, control), ring: control }
    }

    /// The bar's part for it.
    pub(in crate::ui) fn part(&self) -> BarPart<'_> {
        BarPart::Toggle { glyph: &MAGNET, on: self.on, ring: self.ring, tip: &self.tip }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::MagnetWords;
    use crate::locale::Catalog;
    use crate::ui::instruments::instrument_bar::BarPart;

    /// Whether the magnet is lit and ringed.
    fn look(remembered: bool, control: bool) -> (bool, bool) {
        let words = MagnetWords::new(remembered, control, Catalog::english());
        let BarPart::Toggle { on, ring, .. } = words.part() else {
            panic!("the magnet is a toggle");
        };
        (on, ring)
    }

    #[test]
    fn the_magnet_is_lit_as_the_gesture_will_snap_and_ringed_while_ctrl_makes_it_differ() {
        assert_eq!(look(true, false), (true, false), "on at rest: lit");
        assert_eq!(look(false, false), (false, false), "off at rest: plain");
        assert_eq!(look(false, true), (true, true), "off, Ctrl: lit and ringed");
        assert_eq!(look(true, true), (false, true), "on, Ctrl: plain and ringed");
    }

    #[test]
    fn the_tip_follows_what_the_bar_shows() {
        let tip = |remembered, control| match MagnetWords::new(remembered, control, Catalog::english()).part() {
            BarPart::Toggle { tip, .. } => tip.lines().next().unwrap_or_default().to_owned(),
            _ => String::new(),
        };
        assert_eq!(tip(true, false), "Snap to edges: on");
        assert_eq!(tip(true, true), "Snap to edges: off while Ctrl is held");
    }
}
