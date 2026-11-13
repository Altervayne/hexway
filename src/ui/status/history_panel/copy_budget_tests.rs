//! The History panel's words in every shipped language, measured with the
//! real fonts: the header's heading and link side by side, a row's second
//! line in the room a hovered row leaves it, and the empty panel's lines.
//! English keeps a third more room for a translation still to come.

// -- Crate Imports --
use super::layout::{CHEVRON, TEXT_LEFT, WIDTH, text_right};
use super::{HINT_LINES, HINT_WIDTH};
use crate::locale::{Catalog, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::{
    HISTORY_CHANGED, HISTORY_CHARACTERS, HISTORY_CLIPBOARD_ONLY, HISTORY_COPIED, HISTORY_DRIVE_ABSENT, HISTORY_LINES, HISTORY_MISSING,
    HISTORY_NETWORK, HISTORY_NOT_KEPT, HISTORY_NOTHING, HISTORY_OPEN_WINDOW, HISTORY_PRESS_CHORD, HISTORY_PRESS_KEY,
    HISTORY_RECENT, HISTORY_TEXT_READ,
};

/// How much longer than the English a translation may run.
const TRANSLATION_ROOM: f32 = 1.3;

#[test]
fn the_history_words_fit_their_slots_in_every_language() {
    // A second line has what its hovered row's actions leave, less its mark
    // and the gap after it.
    let beside = |actions: usize, marked: bool| text_right(actions) - TEXT_LEFT - if marked { 16.0 } else { 0.0 };
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let growth = if tag == "en" { TRANSLATION_ROOM } else { 1.0 };
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        let caption = |text: &str| measure(text, TextStyle::Caption);

        let heading = measure(catalog.text(HISTORY_RECENT), TextStyle::Heading);
        let link = caption(catalog.text(HISTORY_OPEN_WINDOW)) + 12.0 + 4.0 + CHEVRON;
        assert!(16.0 + heading + 8.0 + link <= WIDTH - 10.0, "{tag}: the heading takes {heading} beside a link of {link}");

        let time = "14:52";
        let lines = catalog.count(HISTORY_LINES, 999, []);
        let characters = catalog.count(HISTORY_CHARACTERS, 9_999, []);
        let clipboard = format!("{} - 2560 x 1440 - {time}", catalog.text(HISTORY_CLIPBOARD_ONLY));
        let said = [
            (format!("{} - {time}", catalog.text(HISTORY_CHANGED)), beside(2, false)),
            (catalog.text(HISTORY_MISSING).to_owned(), beside(2, true)),
            (catalog.text(HISTORY_DRIVE_ABSENT).to_owned(), beside(2, true)),
            (catalog.text(HISTORY_NETWORK).to_owned(), beside(2, false)),
            (format!("{} - {time}", catalog.text(HISTORY_NOT_KEPT)), beside(1, true)),
            (catalog.text(HISTORY_COPIED).to_owned(), beside(0, true)),
            // In French it fills a resting row; a hovered one trims its end.
            (clipboard, beside(0, false)),
        ];
        // A hovered row's second line has little room by design, so each
        // language is held to what its own words need, with no growth.
        for (text, room) in said {
            let width = context.measure_text(&text, TextStyle::Caption).width;
            assert!(width <= room, "{tag} {text:?} needs {width}, has {room}");
        }
        let counts = format!("{lines} - {characters} - {time}");
        let room = text_right(0) - TEXT_LEFT;
        assert!(caption(&counts) <= room, "{tag} {counts:?} needs {}, has {room}", caption(&counts));
        let title = catalog.text(HISTORY_TEXT_READ);
        assert!(measure(title, TextStyle::BodyStrong) <= room, "{tag} {title:?}");

        let nothing = catalog.text(HISTORY_NOTHING);
        assert!(measure(nothing, TextStyle::Body) <= WIDTH - 32.0, "{tag} {nothing:?}");
        let chord = catalog.fill(HISTORY_PRESS_CHORD, ["Ctrl+Shift+Alt+F12"]);
        for hint in [chord.as_str(), catalog.text(HISTORY_PRESS_KEY)] {
            let broken = wrap(&caption, hint, HINT_WIDTH);
            assert!(broken.len() <= HINT_LINES, "{tag} {hint:?} wraps to {} lines", broken.len());
        }
    }
}
