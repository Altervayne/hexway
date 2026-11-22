//! The pre-record bar's Pointer and Clicks toggles' tips: the state, then
//! what a click does to it; and the tip of its "..." button.

// -- Crate Imports --
use crate::locale::{Catalog, TextKey};

const POINTER_ON: TextKey = TextKey::new("hexsnap.record_cursor.pointer_on");
const POINTER_OFF: TextKey = TextKey::new("hexsnap.record_cursor.pointer_off");
const POINTER_CLICK_OFF: TextKey = TextKey::new("hexsnap.record_cursor.pointer_click_off");
const POINTER_CLICK_ON: TextKey = TextKey::new("hexsnap.record_cursor.pointer_click_on");
const CLICKS_ON: TextKey = TextKey::new("hexsnap.record_cursor.clicks_on");
const CLICKS_OFF: TextKey = TextKey::new("hexsnap.record_cursor.clicks_off");
const CLICKS_CLICK_OFF: TextKey = TextKey::new("hexsnap.record_cursor.clicks_click_off");
const CLICKS_CLICK_ON: TextKey = TextKey::new("hexsnap.record_cursor.clicks_click_on");
/// The "..." button that holds the toggles a narrow screen has no room for.
pub const RECORD_MORE: TextKey = TextKey::new("hexsnap.record_cursor.more");

/// The Pointer toggle's tip in two lines, the pointer shown when `on`.
pub fn pointer_tip(on: bool, catalog: &Catalog) -> String {
    let (state, help) = if on { (POINTER_ON, POINTER_CLICK_OFF) } else { (POINTER_OFF, POINTER_CLICK_ON) };
    format!("{}\n{}", catalog.text(state), catalog.text(help))
}

/// The Clicks toggle's tip in two lines, the rings shown when `on`.
pub fn clicks_tip(on: bool, catalog: &Catalog) -> String {
    let (state, help) = if on { (CLICKS_ON, CLICKS_CLICK_OFF) } else { (CLICKS_OFF, CLICKS_CLICK_ON) };
    format!("{}\n{}", catalog.text(state), catalog.text(help))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{clicks_tip, pointer_tip};
    use crate::locale::Catalog;

    #[test]
    fn each_tip_spells_the_state_then_what_a_click_does_in_both_languages() {
        let english = Catalog::english();
        assert_eq!(pointer_tip(true, english), "Pointer: shown\nClick to hide it in the video. Kept for the next recording.");
        assert_eq!(pointer_tip(false, english), "Pointer: hidden\nClick to show it in the video. Kept for the next recording.");
        assert_eq!(clicks_tip(true, english), "Clicks: shown\nA ring marks each click in the video. Click to turn it off.");
        assert_eq!(clicks_tip(false, english), "Clicks: hidden\nA ring marks each click in the video. Click to turn it on.");
        let french = Catalog::bundled("fr").expect("French is bundled");
        assert_eq!(
            pointer_tip(true, french),
            "Pointeur\u{a0}: affich\u{e9}\nCliquer pour le masquer dans la vid\u{e9}o. R\u{e9}glage retenu pour la prochaine."
        );
        assert_eq!(
            pointer_tip(false, french),
            "Pointeur\u{a0}: masqu\u{e9}\nCliquer pour l'afficher dans la vid\u{e9}o. R\u{e9}glage retenu pour la prochaine."
        );
        assert_eq!(
            clicks_tip(true, french),
            "Clics\u{a0}: affich\u{e9}s\nUn anneau marque chaque clic dans la vid\u{e9}o. Cliquer pour les masquer."
        );
        assert_eq!(
            clicks_tip(false, french),
            "Clics\u{a0}: masqu\u{e9}s\nUn anneau marque chaque clic dans la vid\u{e9}o. Cliquer pour les afficher."
        );
    }
}
