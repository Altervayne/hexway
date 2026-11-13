//! The history window's words in every shipped language, measured with the
//! real fonts: a filter's name beside its count in the rail, the sort's link
//! beside the smallest search box in the smallest window, and the foot of a
//! cut list. English keeps a third more room for a translation still to come.

// -- Crate Imports --
use super::draw_rail::{COUNT_GAP, COUNT_RIGHT, NAME_LEFT};
use super::layout::{Frame, MODULES_HISTORY_MINIMUM_SIZE};
use super::sheet::LABEL_WIDTH;
use crate::locale::{Catalog, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::copy::{
    HISTORY_CLIPBOARD_ONLY, HISTORY_FACT_CHARACTERS, HISTORY_FACT_DATE, HISTORY_FACT_LENGTH, HISTORY_FACT_LINES,
    HISTORY_FACT_LOCATION, HISTORY_FACT_MODE, HISTORY_FACT_PIXELS, HISTORY_FACT_SIZE, HISTORY_FACT_TYPE,
    HISTORY_FILTER_ALL, HISTORY_FILTER_COLOURS, HISTORY_FILTER_FAVOURITES, HISTORY_FILTER_MEASURES, HISTORY_FILTER_RECORDINGS,
    HISTORY_FILTER_SCREENSHOTS, HISTORY_FILTER_TEXT, HISTORY_KIND_RECORDING, HISTORY_KIND_SCREENSHOT, HISTORY_LATEST,
    HISTORY_OPEN, HISTORY_SELECTED, HISTORY_SELECT_NONE, HISTORY_SORT_NAME, HISTORY_SORT_NEWEST, HISTORY_SORT_OLDEST,
    HISTORY_SORT_SIZE, HISTORY_TEXT_NOT_KEPT, HISTORY_TIP_COPY, HISTORY_TIP_COPY_FILE,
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
        // The sort's link beside the search box at its least and the view toggle.
        let widest = [HISTORY_SORT_NEWEST, HISTORY_SORT_OLDEST, HISTORY_SORT_NAME, HISTORY_SORT_SIZE]
            .into_iter()
            .map(|key| measure(catalog.text(key), TextStyle::Caption))
            .fold(0.0, f32::max);
        let wanted = 12.0 + widest + 4.0 + 12.0;
        let (field, link, toggle) = frame.strip_parts(wanted, true);
        assert!(field.right + 8.0 <= link.left, "{tag}: the sort link needs {wanted} and meets a search box of {}", field.width());
        assert!(toggle.is_some_and(|toggle| link.right + 8.0 <= toggle.left), "{tag}: the link keeps clear of the toggle");
        let foot = catalog.fill(HISTORY_LATEST, ["500"]);
        assert!(measure(&foot, TextStyle::Caption) <= frame.main.width() - 24.0, "{tag}: the foot {foot:?}");
    }
}

#[test]
fn the_selection_strip_and_the_detail_sheet_words_fit_their_slots_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let frame = Frame::of(MODULES_HISTORY_MINIMUM_SIZE, 40.0, false);
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let growth = if tag == "en" { TRANSLATION_ROOM } else { 1.0 };
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        // The strip: the link at its width and the count of a thousand beside it.
        let link = catalog.text(HISTORY_SELECT_NONE);
        let link_width = measure(link, TextStyle::Caption).ceil() + 16.0;
        let (count, link_box) = frame.selection_parts(link_width);
        let selected = catalog.fill(HISTORY_SELECTED, ["999"]);
        assert!(measure(&selected, TextStyle::BodyStrong) <= count.width(), "{tag}: {selected:?} in {}", count.width());
        assert!(link_box.left > count.right, "{tag}: the link keeps clear of the count");
        // The sheet's labels in their column of 76, and the words of its buttons in a half of 125.
        for key in [
            HISTORY_FACT_TYPE, HISTORY_FACT_DATE, HISTORY_FACT_PIXELS, HISTORY_FACT_LENGTH, HISTORY_FACT_SIZE, HISTORY_FACT_LOCATION,
            HISTORY_FACT_MODE, HISTORY_FACT_LINES, HISTORY_FACT_CHARACTERS,
        ] {
            let label = catalog.text(key);
            assert!(measure(label, TextStyle::Caption) <= LABEL_WIDTH, "{tag}: {label:?} needs {} of {LABEL_WIDTH}", measure(label, TextStyle::Caption));
        }
        // The values the kinds put in the 172 left of a line.
        for key in [HISTORY_KIND_SCREENSHOT, HISTORY_KIND_RECORDING, HISTORY_CLIPBOARD_ONLY] {
            let kind = catalog.text(key);
            assert!(measure(kind, TextStyle::Caption) <= 172.0, "{tag}: {kind:?}");
        }
        for key in [HISTORY_OPEN, HISTORY_TIP_COPY, HISTORY_TIP_COPY_FILE] {
            let words = catalog.text(key);
            let needed = measure(words, TextStyle::Caption) + 14.0 + 6.0 + 16.0;
            assert!(needed <= 125.0, "{tag}: {words:?} needs {needed} of the pair's 125");
        }
        let note = catalog.text(HISTORY_TEXT_NOT_KEPT);
        assert!(measure(note, TextStyle::Caption) <= 240.0, "{tag}: {note:?} under the preview");
    }
}
