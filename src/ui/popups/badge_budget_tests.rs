//! An app's progress words in every language, the pseudo-locale included,
//! measured with the real fonts: under a card's title they fit the card's
//! words line whole, after "Minimized" too in every offered language (the
//! stretched one trims them), and at a list row's end they leave the title
//! room.

// -- Crate Imports --
use super::flyout::FlyoutKind;
use crate::locale::{Catalog, PSEUDO_TAG, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::bar::{LaneState, ProgressShown};
use crate::ui::copy::{PREVIEW_MINIMIZED, progress_words};

/// A card's words line: the card less the icon's column and the end inset.
const CARD_WORDS: f32 = 224.0 - 32.0 - 8.0;
/// The most a list row's words may take, so a title keeps room beside them.
const ROW_WORDS: f32 = 144.0;
/// Where a row's title starts, and its end inset, together.
const TITLE_START: f32 = 8.0 + 8.0 + 16.0 + 12.0 + 8.0 + 8.0;

#[test]
fn the_progress_words_fit_a_card_and_leave_a_row_its_title() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let catalogs = offered_languages().chain([PSEUDO_TAG]).map(|tag| Catalog::bundled(tag).expect("bundled"));
    let row_width = FlyoutKind::Picker.width();
    for catalog in catalogs {
        let tag = catalog.tag();
        for (state, value) in [
            (LaneState::Normal, Some(65535)),
            (LaneState::Normal, Some(65534)),
            (LaneState::Paused, Some(65534)),
            (LaneState::Error, None),
            (LaneState::Unknown, None),
        ] {
            let words = progress_words(ProgressShown { state, value }, catalog);
            let width = context.measure_text(&words, TextStyle::Caption).width;
            assert!(width <= CARD_WORDS, "{tag} {words:?}: {width} on a card");
            let minimized = context.measure_text(catalog.text(PREVIEW_MINIMIZED), TextStyle::Caption).width;
            assert!(minimized <= CARD_WORDS, "{tag}: Minimized on a card");
            let stretched = tag == PSEUDO_TAG;
            assert!(stretched || minimized.ceil() + 8.0 + width <= CARD_WORDS, "{tag} {words:?} after Minimized");
            assert!(width <= ROW_WORDS, "{tag} {words:?}: {width} on a row");
            assert!(row_width - TITLE_START - width >= 64.0, "{tag} {words:?}: the title keeps 64");
        }
    }
}
