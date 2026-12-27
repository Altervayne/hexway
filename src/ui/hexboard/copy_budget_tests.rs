//! The panel's words in every shipped language, measured with the real fonts:
//! the filters and the line of a presentation across the panel, a row's ages
//! and tags beside its line, the buttons, and the welcome over its buttons.
//! English keeps a third more room for a translation still to come.

// -- Crate Imports --
use super::act_states_harness::act_states;
use super::item_menu::Entry;
use super::layout::{BOARD_SIZE, Layout, WELCOME_TEXT_WIDTH};
use super::lines::FILTERS;
use crate::config::BarStyle;
use crate::locale::{Catalog, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::{
    BOARD_AGE_HOURS, BOARD_AGE_MINUTES, BOARD_ANSWER_FIRST, BOARD_CLEARED, BOARD_CLEARED_LEFT, BOARD_COPY, BOARD_DELETE, BOARD_FILE_GONE,
    BOARD_FOLDER, BOARD_FORMATTED, BOARD_LEFT_ITEMS, BOARD_LEFT_KEY, BOARD_LEFT_LIST, BOARD_LEFT_LIST_AND_KEY, BOARD_NEVER_LOST_HEADER, BOARD_NEVER_UNSAVED, BOARD_OPEN_RUNS, BOARD_MISSING, BOARD_NEVER_DONE, BOARD_NEVER_FAILED, BOARD_NOT_CLEARED, BOARD_NOT_NOW, BOARD_OPEN,
    BOARD_PASTE, BOARD_PIN, BOARD_PLAIN_TEXT, BOARD_PRESENTING, BOARD_PRESENTING_KEY, BOARD_SEARCH, BOARD_UNPIN, BOARD_START_KEEPING, BOARD_WELCOME, HISTORY_DAY_YESTERDAY,
};

/// How much longer than the English a translation may run.
const TRANSLATION_ROOM: f32 = 1.3;

#[test]
fn the_panel_s_words_fit_their_places_in_every_language() {
    let layout = Layout { size: BOARD_SIZE, notice: 41.0 };
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let mut over = Vec::new();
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

        let cell = layout.cells()[0].width() - 14.0 - 6.0 - 12.0;
        for words in [BOARD_PLAIN_TEXT, BOARD_OPEN, BOARD_FOLDER, BOARD_COPY, BOARD_PIN, BOARD_UNPIN, BOARD_DELETE] {
            assert!(caption(catalog.text(words)) <= cell, "{tag}: {}", catalog.text(words));
        }
        assert!(measure(catalog.text(BOARD_PASTE), TextStyle::CaptionStrong) <= layout.paste().width() - 70.0, "{tag}");
        let said = [BOARD_FILE_GONE, BOARD_CLEARED, BOARD_CLEARED_LEFT, BOARD_NOT_CLEARED, BOARD_ANSWER_FIRST, BOARD_NEVER_FAILED, BOARD_NEVER_UNSAVED, BOARD_NEVER_LOST_HEADER, BOARD_OPEN_RUNS,
            BOARD_LEFT_ITEMS, BOARD_LEFT_LIST, BOARD_LEFT_LIST_AND_KEY, BOARD_LEFT_KEY];
        for words in said.map(|words| catalog.text(words).to_owned()).into_iter().chain([catalog.fill(BOARD_NEVER_DONE, ["Notepad"])]) {
            if caption(&words) > 348.0 - 44.0 {
                over.push(format!("{tag}: {words} takes {}", caption(&words)));
            }
        }

        let buttons = layout.welcome_buttons(caption(catalog.text(BOARD_NOT_NOW)), (measure(catalog.text(BOARD_START_KEEPING), TextStyle::CaptionStrong), 44.0));
        assert!(buttons[0].left >= 28.0, "{tag}");
        let welcome = wrap(&|text| measure(text, TextStyle::Body), catalog.text(BOARD_WELCOME), WELCOME_TEXT_WIDTH);
        assert!(66.0 + 20.0 * welcome.len() as f32 <= buttons[0].top, "{tag}: the welcome runs to {} lines", welcome.len());
    }
    assert!(over.is_empty(), "too long: {over:#?}");
}

#[test]
fn the_menus_asks_and_lines_hold_their_words_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let mut over = Vec::new();
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let growth = if tag == "en" { TRANSLATION_ROOM } else { 1.0 };
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        for (state, mut panel) in act_states(BarStyle::Premium, catalog) {
            panel.fit_text(&measure);
            if let Some(menu) = panel.acts.menu {
                for line in panel.menu_lines(menu.of) {
                    let (_, words, note) = panel.entry_words(menu.of, line.entry, line.enabled);
                    let taken = measure(&words, TextStyle::Body) + if note.is_empty() { 0.0 } else { context.measure_text(&note, TextStyle::Caption).width + 6.0 };
                    // An app's name is cut where it is long.
                    if line.entry != Entry::NeverKeep && taken > 216.0 {
                        over.push(format!("{tag} {state}: {words} {note} takes {taken}"));
                    }
                }
            }
            if let Some(ask) = panel.ask_layout() {
                assert!(ask.cancel.left >= ask.plate.left + 16.0, "{tag} {state}: the buttons");
                if let Some((words, row)) = ask.tick {
                    assert!(measure(&words, TextStyle::Body) <= row.width() - 24.0, "{tag} {state}: {words}");
                }
            }
            for shown in panel.line_boxes() {
                let right = shown.buttons.last().map_or(shown.bounds.right - 12.0, |(_, button)| button.left - 8.0);
                let words = panel.line_words(shown.line);
                let taken = measure(&words, TextStyle::Caption);
                if taken > right - 34.0 {
                    over.push(format!("{tag} {state}: {words} takes {taken} of {}", right - 34.0));
                }
            }
            if let Some((plate, _)) = panel.undo_boxes() {
                assert!(plate.width() <= 332.0 && plate.left >= 8.0, "{tag} {state}: the Undo takes {}", plate.width());
            }
        }
    }
    assert!(over.is_empty(), "too long: {over:#?}");
}
