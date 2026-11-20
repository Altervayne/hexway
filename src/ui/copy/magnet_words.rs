//! The snapping magnet's words, the same for Hexsnap's bars and Hexspan's: its
//! tip (the mode, then what a click and Ctrl do) and the hint line's Ctrl
//! item, which reads from the remembered mode and whether Ctrl is down.

// -- Crate Imports --
use super::snap_words::{HINT_SKIP_SNAP, HINT_SNAP_OFF};
use crate::locale::{Catalog, TextKey};
use crate::screen_tools::effective_snapping;

const TIP_ON: TextKey = TextKey::new("magnet.tip_on");
const TIP_OFF: TextKey = TextKey::new("magnet.tip_off");
const TIP_HELD_ON: TextKey = TextKey::new("magnet.tip_held_on");
const TIP_HELD_OFF: TextKey = TextKey::new("magnet.tip_held_off");
const CLICK_OFF: TextKey = TextKey::new("magnet.click_off");
const CLICK_ON: TextKey = TextKey::new("magnet.click_on");
const KEPT_ON: TextKey = TextKey::new("magnet.kept_on");
const KEPT_OFF: TextKey = TextKey::new("magnet.kept_off");
const HINT_HOLD_SNAP: TextKey = TextKey::new("magnet.hint_hold_snap");
const HINT_SNAP_ON: TextKey = TextKey::new("magnet.hint_snap_on");

/// The magnet's tip in two lines. At rest: the remembered mode and what a
/// click and Ctrl do to it. With Ctrl down: what the gesture does, and the
/// mode a click changes.
pub fn magnet_tip(remembered: bool, control: bool, catalog: &Catalog) -> String {
    let (mode, help) = match (control, remembered) {
        (false, true) => (TIP_ON, CLICK_OFF),
        (false, false) => (TIP_OFF, CLICK_ON),
        (true, remembered) => {
            let gesture = if effective_snapping(remembered, true) { TIP_HELD_ON } else { TIP_HELD_OFF };
            (gesture, if remembered { KEPT_ON } else { KEPT_OFF })
        }
    };
    format!("{}\n{}", catalog.text(mode), catalog.text(help))
}

/// The words of the hint line's Ctrl item for the remembered mode, as it reads
/// at rest and while Ctrl is down.
pub fn ctrl_hint_words(remembered: bool, control: bool) -> TextKey {
    match (remembered, control) {
        (true, false) => HINT_SKIP_SNAP,
        (true, true) => HINT_SNAP_OFF,
        (false, false) => HINT_HOLD_SNAP,
        (false, true) => HINT_SNAP_ON,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ctrl_hint_words, magnet_tip};
    use crate::locale::Catalog;

    #[test]
    fn the_tip_says_the_mode_and_what_a_click_and_ctrl_do_in_both_languages() {
        let english = Catalog::english();
        assert_eq!(magnet_tip(true, false, english), "Snap to edges: on\nClick to turn off. Hold Ctrl to skip it once.");
        assert_eq!(magnet_tip(false, false, english), "Snap to edges: off\nClick to turn on. Hold Ctrl to snap once.");
        assert_eq!(magnet_tip(true, true, english), "Snap to edges: off while Ctrl is held\nRemembered: on. A click changes that.");
        assert_eq!(magnet_tip(false, true, english), "Snap to edges: on while Ctrl is held\nRemembered: off. A click changes that.");
        let french = Catalog::bundled("fr").expect("French is bundled");
        assert_eq!(
            magnet_tip(true, false, french),
            "Magn\u{e9}tisme des bords\u{a0}: activ\u{e9}\nCliquer pour le d\u{e9}sactiver. Maintenir Ctrl pour l'ignorer une fois."
        );
        assert_eq!(
            magnet_tip(false, true, french),
            "Magn\u{e9}tisme des bords\u{a0}: activ\u{e9} tant que Ctrl est tenu\nR\u{e9}glage retenu\u{a0}: d\u{e9}sactiv\u{e9}. Un clic le change."
        );
    }

    #[test]
    fn the_ctrl_item_flips_its_words_with_the_remembered_mode() {
        let english = Catalog::english();
        let words = |remembered, control| english.text(ctrl_hint_words(remembered, control));
        assert_eq!(words(true, false), "Hold to skip snap");
        assert_eq!(words(true, true), "Snapping is off while held");
        assert_eq!(words(false, false), "Hold to snap");
        assert_eq!(words(false, true), "Snapping is on while held");
        let french = Catalog::bundled("fr").expect("French is bundled");
        assert_eq!(french.text(ctrl_hint_words(false, false)), "Maintenir pour aimanter");
        assert_eq!(french.text(ctrl_hint_words(false, true)), "Aimantation active");
    }
}
