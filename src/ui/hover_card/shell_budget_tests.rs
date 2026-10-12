//! The shell's words in every shipped language and the stretched test one,
//! measured with the real fonts: a Wide row's words fit beside their glyph,
//! the Notifications element's menu rows fit the widest menu, and every card
//! holds its words in four lines with nothing cut.

// -- Crate Imports --
use super::{CardContent, bell_card, indicator_card};
use crate::locale::{Catalog, PSEUDO_TAG, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::copy::{
    FOCUS, FOCUS_END, FOCUS_FOR, FOCUS_MENU, MENU_BACK, NOTIFICATION_SETTINGS, NOTIFICATIONS, OPENS_SETTINGS,
    QUIET_FOR_HALF_HOUR, QUIET_FOR_HOUR, QUIET_MENU, QUIET_MODE, QUIET_TURN_OFF, QUIET_UNTIL_TOMORROW,
    QUIET_UNTIL_TURNED_OFF, ShownText, indicator_short, quiet_words,
};
use crate::ui::status::{InUseShown, IndicatorKind, IndicatorsShown, LanguageShown, QuietShown};

/// A Wide row's room for words: the 224 row less the glyph's 40 and 12 at
/// the end.
const WIDE_WORDS: f32 = 172.0;
/// The room for a menu row's words and its note in the widest menu.
const MENU_ROOM: f32 = 312.0;

fn catalogs() -> impl Iterator<Item = &'static Catalog> {
    offered_languages().chain([PSEUDO_TAG]).map(|tag| Catalog::bundled(tag).expect("bundled"))
}

fn quiet_states() -> [QuietShown; 5] {
    [
        QuietShown::Off,
        QuietShown::Quiet { until: Some((23, 59)) },
        QuietShown::Quiet { until: None },
        QuietShown::Presenting,
        QuietShown::Focus { minutes_left: 88 },
    ]
}

fn busy_indicators() -> IndicatorsShown {
    let long = ShownText::clean("Contoso.EnterpriseVideoConferencing");
    IndicatorsShown {
        in_use: [IndicatorKind::Microphone, IndicatorKind::Camera, IndicatorKind::Location]
            .into_iter()
            .map(|kind| InUseShown { kind, apps: 12, names: Vec::new() })
            .collect(),
        language: Some(LanguageShown { letters: ShownText::clean("FRA"), name: long }),
    }
}

#[test]
fn a_wide_row_s_words_fit_beside_their_glyph() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    // The stretched language trims a Wide row, as its words may.
    for catalog in offered_languages().map(|tag| Catalog::bundled(tag).expect("bundled")) {
        let tag = catalog.tag();
        let mut words: Vec<String> = quiet_states().iter().filter_map(|quiet| quiet_words(*quiet, catalog)).collect();
        words.push(catalog.text(NOTIFICATIONS).to_owned());
        for kind in IndicatorKind::ALL {
            words.push(indicator_short(kind, &busy_indicators(), catalog));
        }
        for word in words {
            let width = context.measure_text(&word, TextStyle::Caption).width;
            assert!(width <= WIDE_WORDS, "{tag} {word:?}: {width}");
        }
    }
}

#[test]
fn the_notifications_menu_fits_the_widest_menu() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for catalog in catalogs() {
        let tag = catalog.tag();
        // The stretched language's note may trim the row, as any menu row may.
        let note = if tag == PSEUDO_TAG { 0.0 } else { context.measure_text(catalog.text(OPENS_SETTINGS), TextStyle::Caption).width + 8.0 };
        let mut rows = vec![(catalog.text(NOTIFICATION_SETTINGS).to_owned(), note)];
        for key in [QUIET_MENU, QUIET_TURN_OFF, FOCUS_MENU, FOCUS_END, QUIET_MODE, FOCUS, QUIET_FOR_HALF_HOUR, QUIET_FOR_HOUR,
            QUIET_UNTIL_TURNED_OFF, MENU_BACK] {
            rows.push((catalog.text(key).to_owned(), 0.0));
        }
        rows.push((catalog.fill(QUIET_UNTIL_TOMORROW, ["08:00"]), 0.0));
        rows.push((catalog.fill(FOCUS_FOR, ["90"]), 0.0));
        for (row, note) in rows {
            let width = context.measure_text(&row, TextStyle::Body).width + note;
            assert!(width <= MENU_ROOM, "{tag} {row:?}: {width}");
        }
    }
}

#[test]
fn every_card_holds_its_words_in_four_lines() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let measure = |text: &str, style| context.measure_text(text, style).width;
    for catalog in catalogs() {
        let tag = catalog.tag();
        let mut cards: Vec<CardContent> = quiet_states().iter().map(|quiet| bell_card(*quiet, catalog)).collect();
        cards.extend(IndicatorKind::ALL.into_iter().map(|kind| indicator_card(kind, &busy_indicators(), catalog)));
        for card in cards {
            let laid = card.layout(&measure, 0.0);
            assert!(laid.lines.len() <= 4, "{tag} {:?}", laid.lines);
            assert!(laid.lines.iter().all(|line| !line.ends_with("...")), "{tag} cut: {:?}", laid.lines);
            assert!(laid.size.width <= 320.0);
        }
    }
}
