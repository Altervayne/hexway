//! The unit picker's rules at their edges: a whole name before a longer one,
//! the button of the side open and the other side's, the unit already shown,
//! a group's header scrolled in with its first unit, Home, End and the pages,
//! and every symbol fitting its column.

// -- Crate Imports --
use super::memory::ConverterMemory;
use super::model::{ConverterModel, Side};
use super::picker::{Picker, PickerLine, Travel};
use super::picker_draw::SYMBOL_WIDTH;
use super::picker_jump::find;
use super::window::ConverterState;
use crate::locale::{Catalog, TextKey};
use crate::render::{RenderDevice, TextStyle};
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

fn lengths() -> Picker {
    let km = unit("km");
    Picker::open(Side::From, km.category(), km)
}

#[test]
fn a_whole_name_comes_before_a_longer_one_that_starts_with_it() {
    let lengths = units_of(unit("km").category());
    assert_eq!(find("m", &lengths, english()), Some(unit("m")), "metres, not millimetres");
    assert_eq!(find("mi", &lengths, english()), Some(unit("mi")), "miles, not the micro prefixes");
}

#[test]
fn the_button_of_the_side_open_closes_its_sheet_and_the_other_side_s_switches_to_its_own() {
    let mut state = ConverterState::new(ConverterModel::opened(ConverterMemory::default(), english()).expect("a model"));
    state.toggle_picker(Side::From);
    state.toggle_picker(Side::To);
    assert_eq!(state.picker_side(), Some(Side::To), "the other button switches the sheet");
    state.toggle_picker(Side::To);
    assert_eq!(state.picker_side(), None, "the same button closes it");
}

#[test]
fn taking_the_unit_already_shown_changes_nothing() {
    let mut model = ConverterModel::opened(ConverterMemory::default(), english()).expect("a model");
    let shown = model.unit(Side::From);
    assert!(!model.pick_unit(Side::From, shown, english()));
    assert!(model.pick_unit(Side::From, unit("ft"), english()));
}

#[test]
fn back_at_the_first_unit_of_a_group_its_header_comes_into_view_with_it() {
    let room = 332.0;
    let mut picker = lengths();
    let placed = picker.placed();
    let small = TextKey::new("unit.group.small");
    let header = placed.iter().position(|line| line.line == PickerLine::Header(small)).expect("a Small scales header");
    let PickerLine::Unit(first) = placed[header + 1].line else { panic!("a unit under the header") };
    let (_, limit) = picker.settled(&placed, room);
    picker.settle(limit, limit, room);
    picker.highlight_unit(first);
    assert_eq!(picker.settled(&placed, room).0, placed[header].top, "scrolled to the header, not to the unit");
}

#[test]
fn home_end_and_the_pages_move_the_highlight_over_units_only_and_stop_at_the_ends() {
    let mut picker = lengths();
    picker.settle(0.0, 300.0, 332.0);
    let units = picker.units();
    let page = 11;
    picker.highlight_unit(units[0]);
    assert!(!picker.travel(Travel::Page(-1)), "no wrap above the first");
    assert!(picker.travel(Travel::Page(1)));
    assert_eq!(picker.highlighted(), Some(units[page]), "a page is as many units as the sheet shows lines");
    assert!(picker.travel(Travel::Last));
    assert_eq!(picker.highlighted(), units.last().copied());
    assert!(!picker.travel(Travel::Page(1)), "none past the last");
    assert!(picker.travel(Travel::First));
    assert_eq!(picker.highlighted(), units.first().copied());
}

#[test]
fn every_symbol_fits_its_column_unless_the_name_is_shown_alone() {
    let device = RenderDevice::new().expect("a render device");
    device
        .draw_pixels(560, 96, |context| {
            for catalog in [english(), french()] {
                for category in categories() {
                    for unit in units_of(category) {
                        let (symbol, name) = (unit.symbol(catalog), catalog.text(unit.name()));
                        if symbol.to_lowercase() == name.to_lowercase() {
                            continue;
                        }
                        let width = context.measure_text(&symbol, TextStyle::Body).width;
                        assert!(width <= SYMBOL_WIDTH, "{} reads {symbol} at {width}", unit.id());
                    }
                }
            }
            Ok(())
        })
        .expect("measured");
}
