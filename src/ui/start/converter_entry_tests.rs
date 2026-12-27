//! Start's ways into the converter: where its action ranks, the "Convert
//! 10 km..." row, which answers offer the window, and Ctrl+Enter and a click
//! on the card's action.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::answers::converter_core::unit_named;
use super::answers::{Moment, Prefill, moment_answer, utc_sources};
use super::apps::{AppList, StartApp};
use super::catalog::{Entry, EntryRun, ResultLine, find};
use super::keys::OPEN_IN_CONVERTER;
use super::start_copy::{HEADER_ACTIONS, HEADER_APPS, HINT_OPEN};
use super::start_tests::opened;
use super::{Start, StartAction, StartActionEntry, StartKey, StartKeyEvent, StartModifiers, StartRun, Target};
use crate::locale::Catalog;
use crate::shortcuts::{Combo, KeyRef, Mods, Scope, Surface, key_by_id};
use crate::ui::copy::{QUICK_ACTIONS, found_by_words};
use crate::ui::widget::QuickAction;

/// Start in the language `tag`, with the Converter action as the application
/// offers it, a second action sharing one of its words, and the installed apps
/// `apps`.
pub(super) fn start_with(tag: &str, apps: &[&str]) -> Start {
    let catalog = Catalog::bundled(tag).expect("bundled");
    let mut start = opened(Vec::new());
    start.catalog = catalog;
    for action in [QuickAction::Converter, QuickAction::Measure, QuickAction::PickColour] {
        let copy = QUICK_ACTIONS.iter().find(|copy| copy.action == action).expect("offered");
        start.actions.push(StartActionEntry {
            label: catalog.text(copy.name).to_owned(),
            action,
            confirm: None,
            keywords: found_by_words(copy, catalog),
            note: None,
        });
    }
    start.apps = AppList {
        apps: apps
            .iter()
            .map(|name| StartApp {
                name: (*name).to_owned(),
                parsing_name: format!("App.{name}"),
                link_target: None,
                module: None,
                is_new: false,
                jump_id: String::new(),
            })
            .collect(),
        known: true,
        identities: Vec::new(),
    };
    start
}

pub(super) fn is_converter(line: &ResultLine) -> bool {
    matches!(line, ResultLine::Entry(entry) if matches!(entry.run, EntryRun::Quick(QuickAction::Converter, None)))
}

pub(super) fn is_prefilled_row(line: &ResultLine) -> bool {
    matches!(line, ResultLine::Entry(entry) if matches!(entry.run, EntryRun::Converter(_)))
}

fn entry_at(lines: &[ResultLine], at: usize) -> &Entry {
    match &lines[at] {
        ResultLine::Entry(entry) => entry,
        other => panic!("{other:?} is not an entry"),
    }
}

pub(super) fn typed(start: &mut Start, query: &str) {
    for character in query.chars() {
        start.on_key(StartKeyEvent::Character(character));
    }
}

pub(super) fn press(start: &mut Start, key: StartKey, modifiers: StartModifiers) -> Option<StartRun> {
    let event = StartKeyEvent::Pressed { key, modifiers, repeat: false };
    let outcome = start.on_key(event);
    start.on_key(StartKeyEvent::Released(key));
    match outcome.action {
        StartAction::Run(run) => Some(run),
        _ => None,
    }
}

const CONTROL: StartModifiers = StartModifiers { shift: false, control: true, alt: false };

// ###########
// # Ranking #
// ###########

#[test]
fn an_exact_word_puts_the_converter_first_above_an_app_of_the_same_name() {
    let start = start_with("en", &["Converter", "Any Video Converter"]);
    for query in ["converter", "Convert", "conversion", "unit conversion", "units", "colour converter", "color converter"] {
        let lines = find(query, &start.searched());
        assert_eq!(lines[0], ResultLine::Header(HEADER_ACTIONS), "{query}");
        assert!(is_converter(&lines[1]), "{query}");
        let entry = entry_at(&lines, 1);
        assert_eq!(entry.subtitle, "Unit and colour conversion");
        assert_eq!(entry.hint, HINT_OPEN);
        assert_eq!(lines.iter().filter(|line| is_converter(line)).count(), 1, "{query}: listed once");
    }
    let lines = find("converter", &start.searched());
    assert!(lines.contains(&ResultLine::Header(HEADER_APPS)), "the apps follow");
}

#[test]
fn a_start_of_the_name_ranks_the_converter_as_any_action() {
    let start = start_with("en", &["Converter"]);
    let lines = find("conv", &start.searched());
    assert_eq!(lines[0], ResultLine::Header(HEADER_APPS), "the app first");
    let at = lines.iter().position(is_converter).expect("listed as an action");
    assert!(at > 1);
    assert_eq!(entry_at(&lines, at).subtitle, "Unit and colour conversion");
}

#[test]
fn the_first_converter_row_is_the_selected_one() {
    let mut start = start_with("en", &["Converter"]);
    typed(&mut start, "converter");
    assert_eq!(start.selected, Some(1));
}

#[test]
fn a_conversion_answer_leaves_the_converter_out() {
    let start = start_with("en", &["Converter"]);
    for query in ["10 km in mi", "#F28C28", "255 in hex"] {
        let lines = find(query, &start.searched());
        assert!(matches!(lines[0], ResultLine::Answer(_)), "{query}");
        assert!(!lines.iter().any(is_converter), "{query}");
        assert!(!lines.iter().any(is_prefilled_row), "{query}");
    }
}

#[test]
fn the_french_words_rank_and_fold_like_the_english_ones() {
    let start = start_with("fr", &["Convertisseur PDF"]);
    for query in ["convertisseur", "unites", "UNIT\u{c9}S", "conversion d'unites", "convertisseur de couleurs"] {
        let lines = find(query, &start.searched());
        assert_eq!(lines[0], ResultLine::Header(HEADER_ACTIONS), "{query}");
        assert!(is_converter(&lines[1]), "{query}");
        assert_eq!(entry_at(&lines, 1).subtitle, "Conversion d'unit\u{e9}s et de couleurs");
    }
    let lines = find("conv", &start.searched());
    assert_eq!(lines[0], ResultLine::Header(HEADER_APPS));
}

// ########
// # Bare #
// ########

#[test]
fn a_value_and_a_unit_offer_the_convert_row() {
    let start = start_with("en", &[]);
    let lines = find("10 km", &start.searched());
    assert_eq!(lines[0], ResultLine::Header(HEADER_ACTIONS));
    let entry = entry_at(&lines, 1);
    assert_eq!(entry.title, "Convert 10 km...");
    assert_eq!(entry.subtitle, "Open the converter with 10 km");
    assert_eq!(entry.hint, HINT_OPEN);
    let EntryRun::Converter(Prefill::Unit { category, from, to, value, dpi }) = &entry.run else {
        panic!("{:?}", entry.run);
    };
    let km = unit_named("km").expect("km");
    assert_eq!((*category, *from, *to, *value, *dpi), (km.category(), km, None, 10.0, None));
    let french = start_with("fr", &[]);
    let lines = find("10 km", &french.searched());
    assert_eq!(entry_at(&lines, 1).title, "Convertir 10 km...");
    assert_eq!(entry_at(&lines, 1).subtitle, "Ouvrir le convertisseur avec 10 km");
    let comma = find("2,5 kg", &french.searched());
    assert_eq!(entry_at(&comma, 1).title, "Convertir 2,5 kg...");
}

#[test]
fn an_unknown_or_ambiguous_unit_or_no_value_offers_nothing() {
    let start = start_with("en", &[]);
    for query in ["10 kmx", "gallon", "10 gallon", "10", "km", "10 -", "2 + 3"] {
        let lines = find(query, &start.searched());
        assert!(!lines.iter().any(is_prefilled_row), "{query}");
    }
}

#[test]
fn a_bare_row_runs_the_window_with_its_prefill() {
    let mut start = start_with("en", &[]);
    typed(&mut start, "10 km");
    let run = press(&mut start, StartKey::Enter, StartModifiers::default());
    assert!(matches!(run, Some(StartRun::OpenConverter(Prefill::Unit { value, .. })) if value == 10.0), "{run:?}");
}

// #########
// # Cards #
// #########

#[test]
fn dates_do_not_open_the_window_from_their_cards() {
    let sources = utc_sources();
    let found = moment_answer("days until 24 dec", Catalog::english(), Moment::now(&sources)).expect("a date");
    assert_eq!(found.open_with, None);
}

#[test]
fn control_enter_opens_the_window_on_the_raw_value_and_enter_still_copies() {
    let mut start = start_with("en", &[]);
    typed(&mut start, "1.23456789 km in m");
    assert!(matches!(&start.lines[0], ResultLine::Answer(_)));
    let run = press(&mut start, OPEN_IN_CONVERTER.0, OPEN_IN_CONVERTER.1);
    let Some(StartRun::OpenConverter(Prefill::Unit { value, to, .. })) = run else {
        panic!("{run:?}");
    };
    assert_eq!(value, 1.234_567_89, "not the six figures");
    assert!(to.is_some());
    let copy = press(&mut start, StartKey::Enter, StartModifiers::default());
    assert_eq!(copy, Some(StartRun::Copy("1234.57 m".to_owned())));
}

#[test]
fn the_tables_entry_for_open_in_converter_is_the_key_start_answers_and_its_keycap_reads_it() {
    let entry = key_by_id("start.open_converter").expect("an entry");
    assert_eq!(entry.scope, Scope::Surface(Surface::Start));
    assert_eq!(entry.keys, [Combo::with(Mods::CONTROL, KeyRef::Enter)]);
    let combo = entry.keys[0];
    let held = StartModifiers { shift: combo.mods.shift, control: combo.mods.control, alt: combo.mods.alt };
    assert_eq!((StartKey::Enter, held), OPEN_IN_CONVERTER, "the handler answers the entry's keys");
    let mut start = start_with("en", &[]);
    typed(&mut start, "10 km in mi");
    assert!(matches!(press(&mut start, StartKey::Enter, held), Some(StartRun::OpenConverter(_))));
    assert_eq!(start.open_in_converter_chord(), "Ctrl+Enter");
    assert_eq!(start_with("fr", &[]).open_in_converter_chord(), "Ctrl+Entr\u{e9}e");
}

#[test]
fn control_enter_does_nothing_new_on_an_answer_with_no_page_or_with_other_modifiers() {
    let mut start = start_with("en", &[]);
    typed(&mut start, "2 + 3");
    assert_eq!(press(&mut start, StartKey::Enter, CONTROL), Some(StartRun::Copy("5".to_owned())));
    let mut start = start_with("en", &[]);
    typed(&mut start, "10 km in mi");
    let shifted = StartModifiers { shift: true, control: true, alt: false };
    assert!(matches!(press(&mut start, StartKey::Enter, shifted), Some(StartRun::Copy(_))));
}

#[test]
fn control_enter_opens_a_colours_card_but_not_its_format_lines() {
    let mut start = start_with("en", &[]);
    typed(&mut start, "#F28C28");
    let run = press(&mut start, StartKey::Enter, CONTROL);
    assert!(matches!(run, Some(StartRun::OpenConverter(Prefill::Colour { alpha: 255, .. }))), "{run:?}");
    start.selected = Some(1);
    assert!(matches!(&start.lines[1], ResultLine::Format(..)));
    assert!(matches!(press(&mut start, StartKey::Enter, CONTROL), Some(StartRun::Copy(_))));
}

#[test]
fn a_click_on_the_cards_action_does_the_same() {
    let mut start = start_with("en", &[]);
    typed(&mut start, "255 in hex");
    let outcome = start.activate_target(Target::OpenInConverter(0), Instant::now());
    assert_eq!(
        outcome.action,
        StartAction::Run(StartRun::OpenConverter(Prefill::Bases { value: 255, base: 10 }))
    );
    let mut plain = start_with("en", &[]);
    typed(&mut plain, "2 + 3");
    let nothing = plain.activate_target(Target::OpenInConverter(0), Instant::now());
    assert_eq!(nothing.action, StartAction::None);
}
