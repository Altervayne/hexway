//! The panel's words in every shipped language, measured with the real fonts:
//! the filters and the line of a presentation across the panel, a row's ages
//! and tags beside its line, the buttons, and the welcome over its buttons.
//! English keeps a third more room for a translation still to come.

// -- Crate Imports --
use super::layout::{BOARD_SIZE, Layout, WELCOME_TEXT_WIDTH};
use super::lines::FILTERS;
use crate::locale::{Catalog, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::{
    BOARD_AGE_HOURS, BOARD_AGE_MINUTES, BOARD_FILE_GONE, BOARD_FORMATTED, BOARD_MISSING, BOARD_NOT_NOW, BOARD_PASTE, BOARD_PLAIN_TEXT,
    BOARD_PRESENTING, BOARD_PRESENTING_KEY, BOARD_SEARCH, BOARD_START_KEEPING, BOARD_WELCOME, HISTORY_DAY_YESTERDAY,
};

/// How much longer than the English a translation may run.
const TRANSLATION_ROOM: f32 = 1.3;

#[test]
fn the_panel_s_words_fit_their_places_in_every_language() {
    let layout = Layout { size: BOARD_SIZE, notice: true };
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let growth = if tag == "en" { TRANSLATION_ROOM } else { 1.0 };
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        let caption = |text: &str| measure(text, TextStyle::Caption);

        let filters: Vec<f32> = FILTERS.iter().map(|(_, name)| caption(catalog.text(*name))).collect();
        let (track, _) = layout.filters(&filters);
        assert!(track.right <= BOARD_SIZE.width - 8.0, "{tag}: the filters end at {}", track.right);
        assert!(measure(catalog.text(BOARD_SEARCH), TextStyle::Body) <= layout.field().width() - 44.0, "{tag}");
        let notice = caption(catalog.text(BOARD_PRESENTING)) + caption(catalog.text(BOARD_PRESENTING_KEY));
        assert!(notice <= BOARD_SIZE.width - 200.0, "{tag}: the line of a presentation takes {notice}");

        // A row keeps some of its 273 for its line beside the widest marks.
        let ages = [catalog.fill(BOARD_AGE_MINUTES, ["59"]), catalog.fill(BOARD_AGE_HOURS, ["23"]), catalog.text(HISTORY_DAY_YESTERDAY).to_owned()];
        let age = ages.iter().map(|age| caption(age)).fold(0.0, f32::max);
        let tag_words = [BOARD_FORMATTED, BOARD_MISSING].map(|words| measure(catalog.text(words), TextStyle::Label) + 9.0);
        let marks = age + 14.0 + 12.0 + tag_words[0].max(tag_words[1]) + 6.0 * 4.0;
        assert!(marks <= 208.0, "{tag}: a row's marks take {marks}");

        let plain = layout.plain().width() - 14.0 - 6.0 - 12.0;
        assert!(caption(catalog.text(BOARD_PLAIN_TEXT)) <= plain, "{tag}");
        assert!(measure(catalog.text(BOARD_PASTE), TextStyle::CaptionStrong) <= layout.paste().width() - 70.0, "{tag}");
        assert!(caption(catalog.text(BOARD_FILE_GONE)) <= 348.0 - 44.0, "{tag}");

        let buttons = layout.welcome_buttons(caption(catalog.text(BOARD_NOT_NOW)), (measure(catalog.text(BOARD_START_KEEPING), TextStyle::CaptionStrong), 44.0));
        assert!(buttons[0].left >= 28.0, "{tag}");
        let welcome = wrap(&|text| measure(text, TextStyle::Body), catalog.text(BOARD_WELCOME), WELCOME_TEXT_WIDTH);
        assert!(66.0 + 20.0 * welcome.len() as f32 <= buttons[0].top, "{tag}: the welcome runs to {} lines", welcome.len());
    }
}
