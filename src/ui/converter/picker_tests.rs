//! The unit picker as data: the sheet's height and the rows it holds at each
//! window height, the group headers and the highlight skipping them, the list
//! following the highlight, the wheel, type-to-jump (case, accents, either
//! language, the pause that clears it), and a tip line for every flagged unit.

// -- Std Imports --
use std::collections::HashSet;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::memory::ConverterMemory;
use super::model::{ConverterModel, Side};
use super::picker::{Picker, PickerLine, SHEET_PADDING, UNIT_HEIGHT, sheet_rect};
use super::picker_jump::{Jump, find};
use super::tip::unit_words;
use super::window::ConverterState;
use crate::locale::{Catalog, TextKey};
use crate::render::LogicalSize;
use crate::ui::start::converter_core::{UnitRef, categories, unit_named, units_of};

fn english() -> &'static Catalog {
    Catalog::english()
}

fn french() -> &'static Catalog {
    Catalog::bundled("fr").expect("bundled")
}

fn unit(id: &str) -> UnitRef {
    unit_named(id).unwrap_or_else(|| panic!("no unit {id}"))
}

fn state(catalog: &Catalog) -> ConverterState {
    ConverterState::new(ConverterModel::opened(ConverterMemory::default(), catalog).expect("a model"))
}

fn lengths() -> Picker {
    let km = unit("km");
    Picker::open(Side::From, km.category(), km)
}

/// A window of the minimum width, `height` tall.
fn narrow(height: f32) -> LogicalSize {
    LogicalSize { width: 560.0, height }
}

/// How many units' lines a full sheet holds at once in a window of `size`.
fn capacity(size: LogicalSize) -> usize {
    ((sheet_rect(size, 10_000.0).height() - SHEET_PADDING * 2.0) / UNIT_HEIGHT).floor() as usize
}

#[test]
fn a_sheet_holds_twelve_lines_at_the_full_height_ten_at_the_minimum_and_no_more_than_its_list() {
    assert_eq!((capacity(narrow(400.0)), capacity(narrow(360.0))), (12, 10));
    let tall = sheet_rect(narrow(400.0), 10_000.0);
    assert_eq!((tall.left, tall.top, tall.right, tall.bottom), (248.0, 52.0, 540.0, 392.0), "8 above the window's foot");
    assert_eq!(sheet_rect(narrow(360.0), 10_000.0).bottom, 352.0);
    let short = sheet_rect(narrow(400.0), UNIT_HEIGHT * 3.0);
    assert_eq!(short.height(), UNIT_HEIGHT * 3.0 + SHEET_PADDING * 2.0, "a short list shrinks the sheet");
}

#[test]
fn a_larger_window_gives_the_sheet_more_lines_and_a_wider_column() {
    let opening = LogicalSize { width: 680.0, height: 460.0 };
    let large = LogicalSize { width: 1000.0, height: 700.0 };
    assert_eq!((capacity(opening), capacity(large)), (14, 22));
    let sheet = sheet_rect(opening, 10_000.0);
    assert_eq!((sheet.left, sheet.right, sheet.bottom), (296.0, 660.0, 452.0), "the page's right edge and 8 above the foot");
    assert!(sheet_rect(large, 10_000.0).width() > sheet.width());
}

#[test]
fn headers_come_with_several_groups_only_and_every_unit_is_listed_once_in_order() {
    for category in categories() {
        let units = units_of(category);
        let groups: HashSet<_> = units.iter().map(|unit| unit.group_name()).collect();
        let picker = Picker::open(Side::From, category, units[0]);
        let headers = picker.lines().iter().filter(|line| matches!(line, PickerLine::Header(_))).count();
        assert_eq!(headers > 0, groups.len() > 1, "headers only for several groups");
        assert_eq!(picker.units(), units, "the units in the picker's order, none twice");
    }
    let lines = lengths();
    let headers = lines.lines().iter().filter(|line| matches!(line, PickerLine::Header(_))).count();
    assert!(headers >= 6, "Length has its browsing groups: {headers}");
}

#[test]
fn every_kind_with_metric_and_imperial_units_lists_both_under_their_headers() {
    let metric = TextKey::new("unit.group.metric");
    let imperial = TextKey::new("unit.group.imperial");
    let mut kinds = 0;
    for category in categories() {
        let units = units_of(category);
        let holds = |name: TextKey| units.iter().any(|unit| unit.group_name() == name);
        if !(holds(metric) && holds(imperial)) {
            continue;
        }
        kinds += 1;
        let mut picker = Picker::open(Side::From, category, units[0]);
        let headers: Vec<TextKey> = picker
            .lines()
            .iter()
            .filter_map(|line| if let PickerLine::Header(name) = line { Some(*name) } else { None })
            .collect();
        assert!(headers.contains(&metric) && headers.contains(&imperial), "{}: {headers:?}", units[0].id());
        let first = picker.lines().iter().position(|line| matches!(line, PickerLine::Header(_)));
        assert_eq!(first, Some(0), "the list opens on a header");
        for _ in 0..units.len() * 2 {
            picker.step(1);
            assert!(picker.highlighted().is_some(), "a header never takes the highlight");
        }
    }
    assert!(kinds >= 5, "Length, Area, Volume, Mass and Speed: {kinds}");
}

#[test]
fn the_highlight_starts_on_the_unit_shown_wraps_round_the_ends_and_never_rests_on_a_header() {
    let mut picker = lengths();
    assert_eq!(picker.highlighted(), Some(unit("km")));
    let units = picker.units();
    let mut walked: Vec<UnitRef> = Vec::new();
    for _ in 0..units.len() * 2 {
        picker.step(1);
        let on = picker.highlighted().expect("a unit, never a header");
        if !walked.contains(&on) {
            walked.push(on);
        }
    }
    assert_eq!(walked.len(), units.len(), "every unit was reached, a header none");
    picker.highlight_unit(units[0]);
    assert!(picker.step(-1));
    assert_eq!(picker.highlighted(), units.last().copied(), "up from the first goes to the last");
    assert!(picker.step(1));
    assert_eq!(picker.highlighted(), units.first().copied());
    assert!(!picker.highlight_unit(units[0]), "already there");
}

#[test]
fn the_list_opens_on_the_unit_shown_and_follows_the_highlight_with_its_header() {
    let room = 332.0;
    let mut picker = Picker::open(Side::From, unit("au").category(), unit("au"));
    let placed = picker.placed();
    let at = |picker: &Picker| placed.iter().find(|line| line.line == PickerLine::Unit(picker.highlighted().expect("a unit"))).copied().expect("placed");
    let (scroll, limit) = picker.settled(&placed, room);
    let shown = at(&picker);
    assert!(shown.top >= scroll && shown.bottom <= scroll + room, "the unit shown is in view when the sheet opens");
    assert!(limit > 0.0, "Length holds more than a sheet");
    picker.settle(scroll, limit, room);
    let last = *picker.units().last().expect("units");
    picker.highlight_unit(last);
    assert_eq!(picker.settled(&placed, room).0, limit, "the last unit scrolls to the end");
    picker.settle(limit, limit, room);
    picker.highlight_unit(picker.units()[0]);
    assert_eq!(picker.settled(&placed, room).0, 0.0, "the first, back at the top with its header");
}

#[test]
fn the_wheel_scrolls_only_an_open_picker_and_stops_at_both_ends() {
    let mut closed = state(english());
    assert!(!closed.scroll_picker(1.0), "no picker, nothing to scroll");
    let mut picker = lengths();
    picker.settle(0.0, 100.0, 332.0);
    let placed = picker.placed();
    assert!(picker.scroll_by(1.0));
    assert_eq!(picker.settled(&placed, 332.0).0, 56.0, "a notch is two lines");
    assert!(picker.scroll_by(5.0));
    assert_eq!(picker.settled(&placed, 332.0).0, 100.0, "stopped at the end");
    assert!(!picker.scroll_by(1.0));
    assert!(picker.scroll_by(-9.0));
    assert_eq!(picker.settled(&placed, 332.0).0, 0.0);
    closed.toggle_picker(Side::From);
    closed.settle_picker((0.0, 200.0, 332.0));
    assert!(closed.scroll_picker(1.0), "open, it moves");
}

#[test]
fn a_jump_finds_by_symbol_name_or_alias_without_case_or_accents_in_either_language() {
    let metric = units_of(unit("km").category());
    let jump = |typed: &str, catalog: &Catalog| find(typed, &metric, catalog);
    assert_eq!(jump("ft", english()), Some(unit("ft")), "a symbol, whole, before ftm");
    assert_eq!(jump("FEET", english()), Some(unit("ft")), "an alias, in capitals");
    assert_eq!(jump("ang", english()), Some(unit("angstrom")), "the start of a name");
    assert_eq!(jump("angstr\u{f6}m", english()), Some(unit("angstrom")), "accents folded");
    assert_eq!(jump("\u{e5}ngstrom", french()), Some(unit("angstrom")), "accents folded the other way");
    assert_eq!(jump("unit\u{e9} astro", english()), Some(unit("au")), "a French name, accents and all, in English");
    assert_eq!(jump("UNITE ASTRO", french()), Some(unit("au")), "the same without them, in capitals");
    assert_eq!(jump("brasse", english()), Some(unit("fathom")), "a name in the other language");
    assert_eq!(jump("zzzz", english()), None);
    assert_eq!(jump("", english()), None);
    let two = [unit("km"), unit("m")];
    assert_eq!(find("ft", &two, english()), None, "only the units listed count");
}

#[test]
fn the_jump_letters_clear_after_a_pause_and_a_letter_after_the_pause_begins_again() {
    let start = Instant::now();
    let mut jump = Jump::default();
    jump.push('f', start);
    jump.push('t', start + Duration::from_millis(900));
    assert_eq!(jump.text(start + Duration::from_millis(2299)), Some("ft"), "1.4 s from the last letter");
    assert_eq!(jump.text(start + Duration::from_millis(2300)), None, "and gone");
    assert_eq!(jump.settle(start + Duration::from_millis(2299)), Some(true));
    assert_eq!(jump.settle(start + Duration::from_millis(2300)), Some(false));
    assert_eq!(jump.settle(start + Duration::from_millis(2301)), None, "nothing left to clear");
    assert!(jump.is_empty());
    jump.push('a', start);
    jump.push('b', start + Duration::from_secs(5));
    assert_eq!(jump.text(start + Duration::from_secs(5)), Some("b"), "after a pause, a new word");
    assert!(jump.pop(start + Duration::from_secs(5)));
    assert!(!jump.pop(start + Duration::from_secs(5)));
    assert_eq!(jump.text(start + Duration::from_secs(5)), None);
}

#[test]
fn typing_sends_the_highlight_a_space_before_any_letter_is_ignored_and_backspace_steps_back() {
    let now = Instant::now();
    let mut state = state(english());
    assert!(!state.type_in_picker('f', now, english()), "no picker open");
    state.toggle_picker(Side::From);
    assert!(!state.type_in_picker(' ', now, english()), "a space opens nothing");
    assert!(state.type_in_picker('f', now, english()));
    assert!(state.type_in_picker('t', now, english()));
    assert_eq!(state.picker.as_ref().and_then(Picker::highlighted), Some(unit("ft")));
    assert_eq!(state.jump_text(now), Some("ft"));
    assert!(state.erase_in_picker(now, english()));
    assert_eq!(state.jump_text(now), Some("f"));
    assert_ne!(state.picker.as_ref().and_then(Picker::highlighted), None);
    assert!(!state.type_in_picker('\u{8}', now, english()), "a control character is no letter");
}

#[test]
fn a_unit_taken_shows_at_once_keeps_the_number_and_closes_the_sheet() {
    let mut state = state(english());
    state.toggle_picker(Side::To);
    assert_eq!(state.picker_side(), Some(Side::To));
    assert!(state.pick_in_picker(Some(unit("ft")), english()));
    assert_eq!(state.picker_side(), None);
    assert_eq!(state.model.unit(Side::To), unit("ft"));
    assert_eq!((state.model.field(Side::From).text(), state.model.field(Side::To).text()), ("1", "3280.84"));
    state.toggle_picker(Side::From);
    state.toggle_picker(Side::From);
    assert_eq!(state.picker_side(), None, "the button again closes it");
    state.toggle_picker(Side::From);
    state.step_picker(1);
    assert!(state.pick_in_picker(None, english()), "Enter takes the highlight");
    assert_ne!(state.model.unit(Side::From), unit("km"));
}

#[test]
fn every_flagged_unit_has_tip_lines_naming_each_flag_in_both_languages() {
    const HISTORICAL: TextKey = TextKey::new("converter.flag_historical");
    const APPROXIMATE: TextKey = TextKey::new("converter.flag_approximate");
    const BRAND: TextKey = TextKey::new("converter.flag_brand");
    assert_eq!(english().text(HISTORICAL), "Historical");
    assert_eq!(french().text(APPROXIMATE), "Approximatif");
    let mut flagged = 0;
    for catalog in [english(), french()] {
        for category in categories() {
            for unit in units_of(category) {
                let lines = unit_words(unit, catalog);
                let carried = [(unit.is_historical(), HISTORICAL), (unit.is_approximate(), APPROXIMATE), (unit.is_brand(), BRAND)];
                for (flag, key) in carried {
                    if flag {
                        flagged += 1;
                        assert!(lines.iter().any(|line| line == catalog.text(key)), "{} lacks {key:?}", unit.id());
                    }
                }
                assert_eq!(lines.is_empty(), !carried.iter().any(|(flag, _)| *flag) && unit.tip().is_none(), "{}", unit.id());
                assert!(lines.iter().all(|line| !line.is_empty()), "{}", unit.id());
            }
        }
    }
    assert!(flagged > 100, "the walk reached the flagged units: {flagged}");
}

