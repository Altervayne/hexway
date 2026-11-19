//! The history window's words in every shipped language, measured with the
//! real fonts: a filter's name beside its count in the rail, the sort's link
//! beside the smallest search box in the smallest window, and the foot of a
//! cut list. English keeps a third more room for a translation still to come.

// -- Crate Imports --
use super::colours::dock_width;
use super::dock::dock_parts;
use super::draw_colours::{INSET, STAR_CELL, TAG, VALUE_LEFT};
use super::draw_format::FORMAT_WIDTH;
use super::draw_rail::{CONFIRM_PADDING, COUNT_GAP, COUNT_RIGHT, NAME_LEFT, QUESTION_LINE, clear_question};
use super::draw_selection_strip::{GAP as STRIP_GAP, LINK_PADDING as STRIP_LINK_PADDING, strip_buttons};
use super::draw_toast::notice_words;
use super::layout::{Frame, MODULES_HISTORY_MINIMUM_SIZE, MODULES_HISTORY_SIZE};
use super::menu::MENU_WIDTH;
use super::sheet::LABEL_WIDTH;
use super::toast::HistoryNotice;
use crate::locale::{Catalog, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::settings_copy::{
    HISTORY_BODY_TEXT, HISTORY_FAVOURITES, HISTORY_HISTORY, HISTORY_LARGE_TEXT, HISTORY_PICK, HISTORY_RATIO, HISTORY_READABLE,
    HISTORY_STRICTER,
};
use crate::ui::copy::{
    HISTORY_CLEAR_GO, HISTORY_CLEAR_HISTORY, HISTORY_CLIPBOARD_ONLY, HISTORY_CONFIRM_CANCEL, HISTORY_DELETE_FILE,
    HISTORY_DELETE_FILES, HISTORY_FACT_CHARACTERS, HISTORY_FACT_DATE, HISTORY_FACT_LENGTH, HISTORY_FACT_LINES,
    HISTORY_FACT_LOCATION, HISTORY_FACT_MODE, HISTORY_FACT_PIXELS, HISTORY_FACT_SIZE, HISTORY_FACT_TEXT, HISTORY_FACT_TYPE,
    HISTORY_TEXT_KEPT,
    HISTORY_FILTER_ALL, HISTORY_FILTER_COLOURS, HISTORY_FILTER_FAVOURITES, HISTORY_FILTER_MEASURES, HISTORY_FILTER_RECORDINGS,
    HISTORY_FILTER_SCREENSHOTS, HISTORY_FILTER_TEXT, HISTORY_KIND_RECORDING, HISTORY_KIND_SCREENSHOT, HISTORY_LATEST,
    HISTORY_OPEN, HISTORY_RECYCLE_GO, HISTORY_RECYCLE_MANY, HISTORY_RECYCLE_QUESTION, HISTORY_REMOVE, HISTORY_REMOVED,
    HISTORY_REMOVE_FROM_HISTORY, HISTORY_REMOVE_MISSING, HISTORY_SELECTED, HISTORY_SELECT_NONE, HISTORY_SORT_NAME,
    HISTORY_SORT_NEWEST, HISTORY_SORT_OLDEST, HISTORY_SORT_SIZE, HISTORY_TEXT_NOT_KEPT, HISTORY_TEXT_TOO_LONG, HISTORY_TIP_COPY,
    HISTORY_TIP_COPY_FILE, HISTORY_TOAST_UNDO,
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
            HISTORY_FACT_MODE, HISTORY_FACT_LINES, HISTORY_FACT_CHARACTERS, HISTORY_FACT_TEXT,
        ] {
            let label = catalog.text(key);
            assert!(measure(label, TextStyle::Caption) <= LABEL_WIDTH, "{tag}: {label:?} needs {} of {LABEL_WIDTH}", measure(label, TextStyle::Caption));
        }
        // The values the kinds put in the 172 left of a line.
        for key in [HISTORY_KIND_SCREENSHOT, HISTORY_KIND_RECORDING, HISTORY_CLIPBOARD_ONLY, HISTORY_TEXT_KEPT] {
            let kind = catalog.text(key);
            assert!(measure(kind, TextStyle::Caption) <= 172.0, "{tag}: {kind:?}");
        }
        for key in [HISTORY_OPEN, HISTORY_TIP_COPY, HISTORY_TIP_COPY_FILE] {
            let words = catalog.text(key);
            let needed = measure(words, TextStyle::Caption) + 14.0 + 6.0 + 16.0;
            assert!(needed <= 125.0, "{tag}: {words:?} needs {needed} of the pair's 125");
        }
        for key in [HISTORY_TEXT_NOT_KEPT, HISTORY_TEXT_TOO_LONG] {
            let note = catalog.text(key);
            assert!(measure(note, TextStyle::Caption) <= 240.0, "{tag}: {note:?} under the preview");
        }
        assert_ne!(catalog.text(HISTORY_TEXT_NOT_KEPT), catalog.text(HISTORY_TEXT_TOO_LONG), "{tag}: the two states read apart");
    }
}

#[test]
fn the_words_that_remove_delete_and_clear_fit_their_slots_in_the_smallest_window_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let frame = Frame::of(MODULES_HISTORY_MINIMUM_SIZE, 40.0, false);
    let rail = frame.rail_items()[0].1.width();
    let last_filter = frame.rail_items().last().expect("rows").1.bottom;
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let growth = if tag == "en" { TRANSLATION_ROOM } else { 1.0 };
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        let caption = |text: &str| measure(text, TextStyle::Caption);
        // Two buttons side by side at their narrow padding.
        let buttons = |go: &str| caption(go) + 16.0 + 6.0 + caption(catalog.text(HISTORY_CONFIRM_CANCEL)) + 16.0;
        // The rail: its links across 176 less their padding, and the Clear confirm under the filters.
        let missing = catalog.fill(HISTORY_REMOVE_MISSING, ["999"]);
        assert!(caption(&missing) <= rail - 12.0, "{tag}: {missing:?}");
        assert!(caption(catalog.text(HISTORY_CLEAR_HISTORY)) + 18.0 <= rail - 12.0, "{tag}: Clear history");
        let inner = rail - 2.0 * CONFIRM_PADDING;
        for results in [false, true] {
            let question = clear_question(catalog, (500, 50), results);
            let lines = wrap(&|text: &str| caption(text), &question, inner).len();
            let (_, clear) = frame.rail_links(false, 2.0 * CONFIRM_PADDING + lines as f32 * QUESTION_LINE + 8.0 + 28.0);
            assert!(clear.top >= last_filter + 4.0, "{tag}: {lines} lines of {question:?} reach the filters");
        }
        assert!(buttons(catalog.text(HISTORY_CLEAR_GO)) <= inner, "{tag}: Clear and Cancel");
        // The sheet: Remove across it with its cross, the link, and the delete's confirm inside its padding.
        assert!(caption(catalog.text(HISTORY_REMOVE_FROM_HISTORY)) + 14.0 + 4.0 + 12.0 <= 256.0, "{tag}: Remove from history");
        assert!(caption(catalog.text(HISTORY_DELETE_FILE)) + 14.0 + 4.0 + 12.0 <= 256.0, "{tag}: Delete file");
        assert!(measure(catalog.text(HISTORY_RECYCLE_QUESTION), TextStyle::BodyStrong) <= 236.0, "{tag}: the question");
        assert!(buttons(catalog.text(HISTORY_RECYCLE_GO)) <= 236.0, "{tag}: the confirm's buttons");
        // The menu's items after their glyph.
        for key in [HISTORY_REMOVE_FROM_HISTORY, HISTORY_DELETE_FILE] {
            assert!(measure(catalog.text(key), TextStyle::Body) <= MENU_WIDTH - 36.0 - 8.0, "{tag}: {:?} in the menu", catalog.text(key));
        }
        // The selection strip, narrowed as far as it goes, keeps 40 for its count.
        let link = caption(catalog.text(HISTORY_SELECT_NONE)) + 2.0 * STRIP_LINK_PADDING;
        let (count, _) = frame.selection_parts(link);
        let (remove, delete, _) = strip_buttons(caption(catalog.text(HISTORY_REMOVE)), caption(catalog.text(HISTORY_DELETE_FILES)))[2];
        assert!(40.0 + STRIP_GAP + remove + STRIP_GAP + delete + STRIP_GAP <= count.width(), "{tag}: the strip over a selection");
        // Its confirm: the question on two lines beside the buttons.
        let asked = catalog.count(HISTORY_RECYCLE_MANY, 999, []);
        let words = count.width() + link + STRIP_GAP - buttons(catalog.text(HISTORY_RECYCLE_GO)) - STRIP_GAP;
        assert!(wrap(&|text: &str| caption(text), &asked, words).len() <= 2, "{tag}: {asked:?} in {words}");
        // The foot: a removal with its Undo, and each notice, in the main area less its margins.
        let room = frame.main.width() - 24.0;
        let removed = catalog.count(HISTORY_REMOVED, 500, []);
        assert!(12.0 + caption(&removed) + 10.0 + caption(catalog.text(HISTORY_TOAST_UNDO)) + 12.0 + 6.0 <= room, "{tag}: {removed:?}");
        for notice in [HistoryNotice::Recycled(999), HistoryNotice::Recycled(1), HistoryNotice::NotDeleted(999), HistoryNotice::NotDeleted(1), HistoryNotice::NotRemoved] {
            let words = notice_words(catalog, notice);
            assert!(24.0 + caption(&words) <= room, "{tag}: {words:?}");
        }
    }
}

#[test]
fn the_clear_question_names_results_while_a_search_is_typed_with_its_count_in_every_language() {
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for (entries, images) in [(1, 0), (3, 0), (1, 1), (7, 2)] {
            let plain = clear_question(catalog, (entries, images), false);
            let results = clear_question(catalog, (entries, images), true);
            assert_ne!(plain, results, "{tag}: {entries} entries, {images} images");
            assert!(results.contains(&entries.to_string()), "{tag}: {results:?} says how many");
            assert_eq!(results.contains(&images.to_string()) && images > 0, images > 0, "{tag}: {results:?} says its images");
        }
    }
    let english = Catalog::bundled("en").expect("bundled");
    assert_eq!(clear_question(english, (1, 0), true), "Clear 1 result? Files and favourites stay.");
    assert_eq!(clear_question(english, (3, 0), true), "Clear 3 results? Files and favourites stay.");
    assert_eq!(clear_question(english, (3, 0), false), "Clear 3 entries? Files and favourites stay.");
}

#[test]
fn the_colours_views_words_fit_the_strip_the_list_and_the_column_in_the_smallest_window_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let docked = |size| {
        let frame = Frame::of(size, 40.0, false);
        frame.docked(Some(dock_width(frame.main.width())))
    };
    let frame = docked(MODULES_HISTORY_MINIMUM_SIZE);
    let parts = dock_parts(frame.dock.expect("docked"));
    let list = frame.list.width();
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let growth = if tag == "en" { TRANSLATION_ROOM } else { 1.0 };
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        // The strip: the sort's link and the copy format beside the search box at its least.
        let widest = [HISTORY_SORT_NEWEST, HISTORY_SORT_OLDEST, HISTORY_SORT_NAME, HISTORY_SORT_SIZE]
            .into_iter()
            .map(|key| measure(catalog.text(key), TextStyle::Caption))
            .fold(0.0, f32::max);
        let wanted = 12.0 + widest + 4.0 + 12.0 + FORMAT_WIDTH + 8.0;
        let (field, room, _) = frame.strip_parts(wanted, false);
        assert!(field.right + 8.0 <= room.left, "{tag}: the sort link and the formats need {wanted} and meet a search box of {}", field.width());
        // At the default size the strip sits over the list alone, and keeps its controls whole there.
        let default = docked(MODULES_HISTORY_SIZE);
        assert!(default.dock.is_some_and(|dock| dock.top == default.main.top), "{tag}: the column runs the full height at 880");
        assert!(12.0 + widest + 4.0 + 12.0 <= 100.0, "{tag}: the sort link needs {} of the 100 the layout counts on", 12.0 + widest + 4.0 + 12.0);
        let (field, room, _) = default.strip_parts(wanted, false);
        assert!(field.right + 8.0 <= room.left && field.width() >= 128.0, "{tag}: a search box of {} beside the formats and the link", field.width());
        assert!(room.right <= default.strip.right - 12.0 + 0.01 && room.left >= default.main.left, "{tag}: the strip is not cut");
        // The list's group names after the rule's room, and the longest colour in its row.
        for key in [HISTORY_FAVOURITES, HISTORY_HISTORY] {
            assert!(measure(catalog.text(key), TextStyle::Label) + 32.0 <= list, "{tag}: {:?}", catalog.text(key));
        }
        // A colour is code, the same in every language: measured as it is.
        let code = |text: &str| context.measure_text(text, TextStyle::Body).width;
        let room = list - 2.0 * INSET - VALUE_LEFT - STAR_CELL - 2.0;
        assert!(code("rgb(255, 255, 255)") <= room, "{tag}: the widest colour needs {} of a row's {room}", code("rgb(255, 255, 255)"));
        assert!(code("rgb(242, 140, 40)") + TAG.0 + 2.0 <= room, "{tag}: a colour and its B in {room}");
        // The column: Pick beside its glyph, a format's value, and the three levels on at most two lines.
        assert!(measure(catalog.text(HISTORY_PICK), TextStyle::CaptionStrong) + 22.0 + 16.0 <= parts.pick.width(), "{tag}: Pick");
        let card = parts.card.width();
        for text in ["rgb(255, 255, 255)", "hsl(359, 100%, 50%)"] {
            assert!(code(text) <= card - 48.0 - 52.0, "{tag}: {text} needs {} in a format row of {card}", code(text));
        }
        let width = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let (side, end) = parts.inner;
        let ratio = context.measure_text(&catalog.fill(HISTORY_RATIO, ["21.0"]), TextStyle::BarValue).width;
        let (mut left, mut lines) = (side + ratio + 12.0, 1);
        for key in [HISTORY_BODY_TEXT, HISTORY_LARGE_TEXT, HISTORY_STRICTER] {
            let whole = 16.0 + width(catalog.text(key));
            assert!(whole <= end - side, "{tag}: {:?} across the column", catalog.text(key));
            if left + whole > end && left > side {
                (left, lines) = (side, lines + 1);
            }
            left += whole + 12.0;
        }
        assert!(lines <= 2, "{tag}: the ratio and the levels take {lines} lines");
        let sample = measure(catalog.text(HISTORY_READABLE), TextStyle::Body);
        assert!(54.0 + sample + 48.0 <= parts.specimen.width(), "{tag}: {:?} in the specimen of {}", catalog.text(HISTORY_READABLE), parts.specimen.width());
    }
}
