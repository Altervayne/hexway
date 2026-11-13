//! The history window's words in every shipped language, measured with the
//! real fonts: a filter's name beside its count in the rail, the sort's link
//! beside the smallest search box in the smallest window, and the foot of a
//! cut list. English keeps a third more room for a translation still to come.

// -- Crate Imports --
use super::draw_rail::{COUNT_GAP, COUNT_RIGHT, NAME_LEFT};
use super::layout::{Frame, MODULES_HISTORY_MINIMUM_SIZE};
use crate::locale::{Catalog, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::copy::{
    HISTORY_FILTER_ALL, HISTORY_FILTER_COLOURS, HISTORY_FILTER_FAVOURITES, HISTORY_FILTER_MEASURES, HISTORY_FILTER_RECORDINGS,
    HISTORY_FILTER_SCREENSHOTS, HISTORY_FILTER_TEXT, HISTORY_LATEST, HISTORY_SORT_NAME, HISTORY_SORT_NEWEST,
    HISTORY_SORT_OLDEST, HISTORY_SORT_SIZE,
};

/// How much longer than the English a translation may run.
const TRANSLATION_ROOM: f32 = 1.3;

#[test]
fn the_history_words_fit_their_slots_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let frame = Frame::of(MODULES_HISTORY_MINIMUM_SIZE, 40.0, true);
    let rail_row = frame.rail_items()[0].1.width();
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let growth = if tag == "en" { TRANSLATION_ROOM } else { 1.0 };
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        let count = context.measure_text("999", TextStyle::Caption).width;
        let room = rail_row - NAME_LEFT - COUNT_RIGHT - COUNT_GAP - count;
        for key in [
            HISTORY_FILTER_ALL,
            HISTORY_FILTER_SCREENSHOTS,
            HISTORY_FILTER_RECORDINGS,
            HISTORY_FILTER_TEXT,
            HISTORY_FILTER_COLOURS,
            HISTORY_FILTER_FAVOURITES,
            HISTORY_FILTER_MEASURES,
        ] {
            let name = catalog.text(key);
            assert!(measure(name, TextStyle::Body) <= room, "{tag}: {name} needs {}, has {room}", measure(name, TextStyle::Body));
        }
        let (field, _) = frame.strip_parts(0.0);
        let widest = [HISTORY_SORT_NEWEST, HISTORY_SORT_OLDEST, HISTORY_SORT_NAME, HISTORY_SORT_SIZE]
            .into_iter()
            .map(|key| measure(catalog.text(key), TextStyle::Caption))
            .fold(0.0, f32::max);
        let wanted = 12.0 + widest + 4.0 + 12.0;
        assert!(wanted <= frame.main.right - 12.0 - 8.0 - field.right, "{tag}: the sort link needs {wanted} beside a search box of {}", field.width());
        let foot = catalog.fill(HISTORY_LATEST, ["500"]);
        assert!(measure(&foot, TextStyle::Caption) <= frame.main.width() - 24.0, "{tag}: the foot {foot:?}");
    }
}
