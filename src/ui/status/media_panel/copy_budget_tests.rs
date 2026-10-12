//! The media panel's words in every shipped language, measured with the
//! real fonts: a row's state between its title and its play button, the
//! other players' heading and a live stream's tag in Console's capitals, and
//! the line said once nothing plays. English keeps a third more room for a
//! translation still to come.

// -- Crate Imports --
use super::WIDTH;
use crate::locale::{Catalog, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::copy::{MEDIA_LIVE, MEDIA_PAUSED, MEDIA_PLAYING, NOTHING_PLAYING, OTHER_PLAYERS, console_upper};

/// How much longer than the English a translation may run.
const TRANSLATION_ROOM: f32 = 1.3;
/// A row's state, between the title's end and the play button.
const STATE_ROOM: f32 = 296.0 - 232.0;
/// A line across the panel, inside its insets.
const LINE_ROOM: f32 = WIDTH - 32.0;

#[test]
fn the_media_words_fit_their_slots_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let growth = if tag == "en" { TRANSLATION_ROOM } else { 1.0 };
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        for state in [MEDIA_PLAYING, MEDIA_PAUSED] {
            let text = catalog.text(state);
            let width = measure(text, TextStyle::Caption);
            assert!(width <= STATE_ROOM, "{tag} {text:?} needs {width}, has {STATE_ROOM}");
        }
        for heading in [OTHER_PLAYERS, MEDIA_LIVE] {
            let text = console_upper(catalog.text(heading));
            let width = measure(&text, TextStyle::Label);
            assert!(width <= LINE_ROOM, "{tag} {text:?} needs {width}, has {LINE_ROOM}");
        }
        let nothing = catalog.text(NOTHING_PLAYING);
        let width = measure(nothing, TextStyle::Body);
        assert!(width <= LINE_ROOM, "{tag} {nothing:?} needs {width}, has {LINE_ROOM}");
    }
}
