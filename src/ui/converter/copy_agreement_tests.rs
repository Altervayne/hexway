//! The converter copies what Start copies: for each query, Start's answer
//! card hands its conversion to the window (Ctrl+Enter) and copies its result
//! (Enter), and the window opened on that hand-over copies the same text, in
//! English and in French; so do the Colour and Number bases pages, by the
//! code of the row that matches Start's.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::memory::ConverterMemory;
use super::model::ConverterModel;
use super::window::ConverterState;
use crate::calendar::{FixedOffset, RegionalFormat, ZoneProvider, ZoneRules};
use crate::config::{BarStyle, PanelSide, StartLayout};
use crate::locale::Catalog;
use crate::ui::start::{
    AnswerSources, Prefill, START_SIZE, Start, StartAction, StartContent, StartKey, StartKeyEvent, StartModifiers, StartPlacement,
    StartRun,
};

/// Every place keeps UTC: no answer here reads a zone.
struct Utc;

impl ZoneProvider for Utc {
    fn resolve(&self, _id: &str) -> Option<Box<dyn ZoneRules>> {
        None
    }

    fn local(&self) -> Box<dyn ZoneRules> {
        Box::new(FixedOffset(0))
    }
}

/// Start open in `catalog`'s language with `query` typed.
fn start_on(query: &str, catalog: &'static Catalog) -> Start {
    let mut start = Start::new(catalog);
    let content = StartContent {
        catalog,
        layout: StartLayout::default(),
        actions: Vec::new(),
        style: BarStyle::Premium,
        side: PanelSide::Right,
        lock_layout: false,
        lock_layout_in_config: false,
        commands: Default::default(),
        windows: Vec::new(),
        answer_sources: AnswerSources { zones: Rc::new(Utc), region: RegionalFormat::FALLBACK },
        account: Default::default(),
    };
    start.prepare_open(content, StartPlacement { size: START_SIZE, seam: None, flush_edge: None, account_layout: Default::default(), notch_size: Default::default() });
    for character in query.chars() {
        start.on_key(StartKeyEvent::Character(character));
    }
    start
}

/// What Start runs for Enter pressed with `modifiers`.
fn run(start: &mut Start, modifiers: StartModifiers) -> Option<StartRun> {
    let outcome = start.on_key(StartKeyEvent::Pressed { key: StartKey::Enter, modifiers, repeat: false });
    start.on_key(StartKeyEvent::Released(StartKey::Enter));
    match outcome.action {
        StartAction::Run(run) => Some(run),
        _ => None,
    }
}

/// What `query`'s answer hands the window, and Start's copy of it.
fn answered(query: &str, catalog: &'static Catalog) -> (Prefill, String) {
    let control = StartModifiers { control: true, ..StartModifiers::default() };
    let Some(StartRun::OpenConverter(prefill)) = run(&mut start_on(query, catalog), control) else {
        panic!("{} {query}: no answer opens the window", catalog.tag());
    };
    let Some(StartRun::Copy(start_copy)) = run(&mut start_on(query, catalog), StartModifiers::default()) else {
        panic!("{} {query}: no answer copies", catalog.tag());
    };
    (prefill, start_copy)
}

/// Start's copy of `query`'s answer, and the window's copy once the answer
/// opens it.
fn copies(query: &str, catalog: &'static Catalog) -> (String, Option<String>) {
    let (prefill, start_copy) = answered(query, catalog);
    let mut model = ConverterModel::opened(ConverterMemory::default(), catalog).expect("a model");
    assert!(model.prefill(&prefill, catalog), "{query}");
    (start_copy, model.copy_text(catalog))
}

const ENGLISH: [&str; 15] = [
    "10 km in mi",
    "1.23456789 km in m",
    "72 f to c",
    "-40 c to f",
    "5 kg -> lb",
    "100 kmh in mph",
    "2 l in us gal",
    "90 min in h",
    "1 GB in MB",
    "1 TB in GiB",
    "1 kwh in kcal",
    "1 atm in hpa",
    "180 deg in rad",
    "350 f in gas mark",
    "12 pt in px at 144 dpi",
];

const FRENCH: [&str; 15] = [
    "10 km en mi",
    "1,5 Go en Mo",
    "72 f en c",
    "-40 c en f",
    "5 kg en lb",
    "100 kmh en mph",
    "90 min en h",
    "1 kwh en kcal",
    "1 atm en hpa",
    "180 deg en rad",
    "2,5 l en ml",
    "0 c en k",
    "3,7 mi en km",
    "1 kgf en lbf",
    "1 acre en m2",
];

#[test]
fn an_answer_stating_no_density_reads_pixels_at_the_default_one_again() {
    let english = Catalog::english();
    let mut model = ConverterModel::opened(ConverterMemory::default(), english).expect("a model");
    for query in ["12 pt in px at 144 dpi", "10 px in pt", "225 f in gas mark"] {
        let (prefill, start_copy) = answered(query, english);
        assert!(model.prefill(&prefill, english), "{query}");
        assert_eq!(model.copy_text(english).as_deref(), Some(start_copy.as_str()), "{query}");
    }
    assert_eq!(model.copy_text(english).as_deref(), Some("gas mark 1/4"));
}

#[test]
fn the_colour_and_bases_pages_copy_the_codes_start_copies_in_both_languages() {
    for (tag, colours, bases) in [
        ("en", [("rgb(242, 140, 40)", 0), ("#F28C28", 1), ("#F28C2880", 1), ("hsl(30, 89%, 55%)", 0)], [("255 in hex", 3), ("ff hex to bin", 0), ("0b1010 in dec", 2), ("17 dec to oct", 1)]),
        ("fr", [("rgb(242, 140, 40)", 0), ("#F28C28", 1), ("#F28C2880", 1), ("hsl(30, 89%, 55%)", 0)], [("255 en hex", 3), ("ff hex en bin", 0), ("0b1010 en dec", 2), ("17 dec en oct", 1)]),
    ] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let mut state = ConverterState::new(ConverterModel::opened(ConverterMemory::default(), catalog).expect("a model"));
        for (query, row) in colours.into_iter().chain(bases) {
            let (prefill, start_copy) = answered(query, catalog);
            assert!(state.apply_prefill(&prefill, catalog), "{tag} {query}");
            assert_eq!(state.row_code(row).as_deref(), Some(start_copy.as_str()), "{tag} {query}");
        }
    }
}

#[test]
fn the_bases_page_copies_what_start_copies_for_negatives_and_for_numbers_past_the_signed_range() {
    for (tag, queries) in [
        ("en", ["-10 in hex", "-10 in bin", "-10 in dec", "-10 in oct", "18446744073709551615 in hex", "18446744073709551615 in dec", "-1 in hex", "-9223372036854775808 in hex"]),
        ("fr", ["-10 en hex", "-10 en binaire", "-10 en d\u{e9}cimal", "-10 en octal", "18446744073709551615 en hex", "18446744073709551615 en d\u{e9}cimal", "-1 en hex", "-9223372036854775808 en hex"]),
    ] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let mut state = ConverterState::new(ConverterModel::opened(ConverterMemory::default(), catalog).expect("a model"));
        let rows = [3, 0, 2, 1, 3, 2, 3, 3];
        for (query, row) in queries.into_iter().zip(rows) {
            let (prefill, start_copy) = answered(query, catalog);
            assert!(state.apply_prefill(&prefill, catalog), "{tag} {query}");
            assert_eq!(state.row_code(row).as_deref(), Some(start_copy.as_str()), "{tag} {query}");
        }
    }
}

#[test]
fn the_window_copies_what_start_copies_for_thirty_queries_in_both_languages() {
    for (tag, queries) in [("en", ENGLISH), ("fr", FRENCH)] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for query in queries {
            let (start_copy, window_copy) = copies(query, catalog);
            assert_eq!(window_copy.as_deref(), Some(start_copy.as_str()), "{tag} {query}");
        }
    }
}
