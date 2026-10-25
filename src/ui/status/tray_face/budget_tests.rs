//! The tray's words in every shipped language and the stretched test one,
//! measured with the real fonts: the hidden icons' face holds its foot, its
//! empty line, its filter hint and its section headers; Hexway's menu for an
//! icon fits the widest menu; and every tray card holds its words in four
//! lines with nothing cut.

// -- Crate Imports --
use super::layout::{PADDING, WIDTH};
use crate::locale::{Catalog, PSEUDO_TAG, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::copy::{
    ShownText, TRAY_FILTER_HINT, TRAY_HIDDEN_ICONS, TRAY_MOVE_HIDDEN, TRAY_NO_HIDDEN, TRAY_NO_ICONS, TRAY_ON_THE_BAR,
    TRAY_SETTINGS, TRAY_SETTINGS_SHORT, TRAY_SHOW_ON_BAR, chevron_lines, tray_icon_lines,
};
use crate::ui::hover_card::CardContent;

/// The foot's link, the filter and the headers inside the face's padding,
/// and the empty face's line inside its own inset.
const FOOT_ROOM: f32 = WIDTH - PADDING * 2.0;
const LINE_ROOM: f32 = WIDTH - 32.0;
/// The room for a menu row's words in the widest menu.
const MENU_ROOM: f32 = 312.0;

fn catalogs() -> impl Iterator<Item = &'static Catalog> {
    offered_languages().chain([PSEUDO_TAG]).map(|tag| Catalog::bundled(tag).expect("bundled"))
}

#[test]
fn the_face_holds_its_foot_its_lines_and_its_headers() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for catalog in catalogs() {
        let tag = catalog.tag();
        let foot = context.measure_text(catalog.text(TRAY_SETTINGS_SHORT), TextStyle::Caption).width;
        assert!(foot <= FOOT_ROOM, "{tag} foot: {foot}");
        for key in [TRAY_NO_HIDDEN, TRAY_NO_ICONS] {
            let width = context.measure_text(catalog.text(key), TextStyle::Caption).width;
            assert!(width <= LINE_ROOM, "{tag} {:?}: {width}", catalog.text(key));
        }
        // The stretched language trims the hint, as a hint may.
        let hint = context.measure_text(catalog.text(TRAY_FILTER_HINT), TextStyle::Caption).width;
        assert!(hint <= FOOT_ROOM || tag == PSEUDO_TAG, "{tag} hint: {hint}");
        for key in [TRAY_ON_THE_BAR, TRAY_HIDDEN_ICONS] {
            let width = context.measure_text(catalog.text(key), TextStyle::Label).width;
            assert!(width <= FOOT_ROOM, "{tag} {:?}: {width}", catalog.text(key));
        }
    }
}

#[test]
fn hexway_s_menu_for_an_icon_fits_the_widest_menu() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for catalog in catalogs() {
        for key in [TRAY_SHOW_ON_BAR, TRAY_MOVE_HIDDEN, TRAY_SETTINGS] {
            let width = context.measure_text(catalog.text(key), TextStyle::Body).width;
            assert!(width <= MENU_ROOM, "{} {:?}: {width}", catalog.tag(), catalog.text(key));
        }
    }
}

#[test]
fn every_tray_card_holds_its_words_in_four_lines() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let measure = |text: &str, style| context.measure_text(text, style).width;
    let tip = [ShownText::clean("Contoso Enterprise Sync Assistant")];
    for catalog in catalogs() {
        let tag = catalog.tag();
        let cards = [
            chevron_lines(0, catalog),
            chevron_lines(1, catalog),
            chevron_lines(99, catalog),
            tray_icon_lines("Contoso Enterprise Sync Assistant", &tip, true, true, catalog),
            tray_icon_lines("", &[], true, false, catalog),
        ];
        for lines in cards {
            let laid = CardContent { title: None, lines }.layout(&measure, 0.0);
            assert!(laid.lines.len() <= 4, "{tag} {:?}", laid.lines);
            assert!(laid.lines.iter().all(|line| !line.ends_with("...")), "{tag} cut: {:?}", laid.lines);
        }
    }
}

#[test]
fn a_card_says_what_hexway_adds_under_the_app_s_own_words() {
    let english = Catalog::english();
    let tip = [ShownText::clean("Sync"), ShownText::clean("2 files left")];
    assert_eq!(tray_icon_lines("Sync", &tip, false, false, english), ["Sync", "2 files left"]);
    assert_eq!(
        tray_icon_lines("Sync", &tip, true, true, english),
        ["Sync: its icon could not be read", "2 files left", "Runs as administrator: open it from its own window"]
    );
    assert_eq!(tray_icon_lines("", &[], true, false, english), ["An app's icon could not be read"]);
    let volume = [ShownText::clean("Speakers: 52%")];
    assert_eq!(
        tray_icon_lines("Volume (Windows)", &volume, true, false, english),
        ["Volume (Windows): its icon could not be read"],
        "one of Windows' own goes by its fixed name"
    );
    assert_eq!(chevron_lines(0, english), ["Show hidden icons"]);
    assert_eq!(chevron_lines(1, english), ["Show hidden icons, 1 new message"]);
    assert_eq!(chevron_lines(2, english), ["Show hidden icons, 2 new messages"]);
}
