//! The converter window's Tools pages and density field as the settings view
//! drives them: every control found where it is drawn, Tab and Enter and
//! typing on a page's rows, a refused row, the rail choosing a page, the
//! density field with a pixel, and Ctrl+Shift+S doing nothing off the unit
//! page.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::capture::{ChordKey, ChordKeyEvent};
use super::converter_picker_tests::{bounds_of, draw_at, sized};
use super::converter_window_tests::{centre, converter_hits, draw, is_scroll_bar, press, type_text, window};
use super::outcome::SettingsAction;
use super::target::Target;
use super::{ConverterAction, SettingsView};
use crate::config::BarStyle;
use crate::render::theme::Rgb8;
use crate::render::{LogicalRect, RenderDevice};
use crate::ui::converter::{ConverterTarget, Side};
use crate::ui::start::converter_core::unit_named;
use crate::ui::start::{Prefill, StartButton, StartKey, StartModifiers, StartPointerEvent};

fn stop(target: ConverterTarget) -> Option<Target> {
    Some(Target::Converter(target))
}

fn colour_window(tag: &str, style: BarStyle) -> SettingsView {
    let mut view = window(tag, style);
    assert!(view.converter_prefill(&Prefill::Colour { rgb: Rgb8::new(242, 140, 40), alpha: 255 }));
    view
}

fn pixel_window() -> SettingsView {
    let mut view = window("en", BarStyle::Premium);
    let (points, pixel) = (unit_named("pt").expect("pt"), unit_named("px").expect("px"));
    assert!(view.converter_prefill(&Prefill::Unit { category: points.category(), from: points, to: Some(pixel), value: 12.0, dpi: None }));
    view
}

fn texts(view: &SettingsView, rows: usize) -> Vec<String> {
    let state = view.converter.as_ref().expect("a converter");
    (0..rows).map(|at| state.row_code(at).unwrap_or_default()).collect()
}

#[test]
fn an_answer_opens_the_colour_page_with_every_row_found_where_it_is_drawn_and_the_unit_page_gone() {
    let device = RenderDevice::new().expect("a render device");
    let whole = LogicalRect { left: 0.0, top: 0.0, right: 560.0, bottom: 400.0 };
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            let mut view = colour_window(tag, style);
            assert_eq!(view.focus, stop(ConverterTarget::Row(0)), "the first row has the focus");
            draw(&device, &mut view);
            let hits = converter_hits(&view);
            for at in 0..6 {
                for target in [ConverterTarget::Row(at), ConverterTarget::RowCopy(at)] {
                    let (bounds, _) = hits.iter().find(|(_, hit)| *hit == target).unwrap_or_else(|| panic!("{tag} {target:?}"));
                    assert!(bounds.left >= whole.left && bounds.right <= whole.right && bounds.bottom <= whole.bottom, "{tag} {target:?}");
                    assert_eq!(view.hit_at(centre(*bounds)), Some(Target::Converter(target)), "{tag} {style:?} {target:?}");
                }
            }
            let gone = |hit: &ConverterTarget| matches!(hit, ConverterTarget::Field(_) | ConverterTarget::Unit(_) | ConverterTarget::Swap | ConverterTarget::Copy | ConverterTarget::Dpi);
            assert!(!hits.iter().any(|(_, hit)| gone(hit)), "{tag}: no control of the unit page");
            for (index, (bounds, target)) in hits.iter().enumerate() {
                for (other, other_target) in &hits[index + 1..] {
                    let apart = bounds.right <= other.left || other.right <= bounds.left || bounds.bottom <= other.top || other.bottom <= bounds.top;
                    assert!(apart || is_scroll_bar(*target) || is_scroll_bar(*other_target), "{tag} {target:?} overlaps {other_target:?}");
                }
            }
            assert!(view.caret().is_some(), "{tag}: the row has its caret");
        }
    }
}

#[test]
fn enter_copies_the_row_tab_walks_the_six_rows_and_typing_in_one_writes_the_others() {
    let mut view = colour_window("en", BarStyle::Premium);
    let plain = StartModifiers::default();
    assert_eq!(press(&mut view, StartKey::Enter, plain), SettingsAction::Converter(ConverterAction::Copy("#F28C28".to_owned())));
    let state = view.converter.as_ref().expect("a converter");
    assert_eq!(state.copied_row, Some(0), "the check shows on that row");
    assert!(state.shows_copied(Instant::now()));
    let mut walked = Vec::new();
    for _ in 0..6 {
        press(&mut view, StartKey::Tab, plain);
        walked.push(view.focus);
    }
    let expected: Vec<Option<Target>> = (1..6).map(|at| stop(ConverterTarget::Row(at))).chain([stop(ConverterTarget::Search)]).collect();
    assert_eq!(walked, expected, "one stop for each row, then round to the search box");
    view.focus = stop(ConverterTarget::Row(1));
    type_text(&mut view, "0, 0, 255");
    assert_eq!(texts(&view, 6)[..2], ["#0000FF", "rgb(0, 0, 255)"]);
    let shown = view.converter.as_ref().expect("a converter").tools.colour().row(1).text().to_owned();
    assert_eq!(shown, "0, 0, 255", "the row typed in keeps its text");
    assert_eq!(press(&mut view, StartKey::Enter, plain), SettingsAction::Converter(ConverterAction::Copy("rgb(0, 0, 255)".to_owned())));
    type_text(&mut view, "x");
    assert_eq!(texts(&view, 6)[1], "", "a row that does not read has nothing to copy");
    assert_eq!(press(&mut view, StartKey::Enter, plain), SettingsAction::None);
    assert_eq!(texts(&view, 6)[0], "#0000FF", "the others stay on the last colour");
}

#[test]
fn a_press_on_a_page_of_the_rail_shows_it_and_the_pages_name_is_the_one_selected() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    draw(&device, &mut view);
    // The Tools group sits below the fold of the list: scroll it into view.
    view.converter.as_mut().expect("a converter").rail.scroll_by(10.0);
    draw(&device, &mut view);
    let row = converter_hits(&view).into_iter().find(|(_, target)| matches!(target, ConverterTarget::Tool(_))).expect("a Tools row");
    let ConverterTarget::Tool(tool) = row.1 else { unreachable!() };
    let at = centre(row.0);
    let pressed = StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers: StartModifiers::default(), touch: false };
    view.on_pointer(pressed, Instant::now());
    view.on_pointer(StartPointerEvent::Released { position: at, button: StartButton::Primary, modifiers: StartModifiers::default() }, Instant::now());
    assert_eq!(view.converter.as_ref().expect("a converter").tools.shown(), Some(tool));
    assert_eq!(view.focus, stop(ConverterTarget::Rail), "the focus rests on the rail's stop");
    draw(&device, &mut view);
    assert!(converter_hits(&view).iter().any(|(_, target)| matches!(target, ConverterTarget::Row(_))), "its rows answer");
}

#[test]
fn the_tools_pages_and_the_density_field_fit_each_height_scale_language_and_style() {
    let device = RenderDevice::new().expect("a render device");
    let (points, pixel) = (unit_named("pt").expect("pt"), unit_named("px").expect("px"));
    let answers = [
        Prefill::Colour { rgb: Rgb8::new(242, 140, 40), alpha: 128 },
        Prefill::Bases { value: u64::MAX, base: 10 },
        Prefill::Unit { category: points.category(), from: points, to: Some(pixel), value: 12.0, dpi: Some(9600.0) },
    ];
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for (height, percent) in [(400.0, 100), (400.0, 250), (360.0, 100), (360.0, 150), (360.0, 250)] {
                for answer in &answers {
                    let wanted = format!("{tag} {style:?} {height} at {percent}: {answer:?}");
                    let mut view = sized(tag, style, height);
                    assert!(view.converter_prefill(answer), "{wanted}");
                    draw_at(&device, &mut view, percent);
                    let hits = converter_hits(&view);
                    for (index, (bounds, target)) in hits.iter().enumerate() {
                        let inside = bounds.left >= 0.0 && bounds.right <= 560.0 && bounds.top >= 0.0 && bounds.bottom <= height - 36.0;
                        assert!(inside || is_scroll_bar(*target) || matches!(target, ConverterTarget::Pin | ConverterTarget::Search | ConverterTarget::SearchClear | ConverterTarget::Category(_) | ConverterTarget::Tool(_)), "{wanted}: {target:?} at {bounds:?}");
                        for (other, other_target) in &hits[index + 1..] {
                            let apart = bounds.right <= other.left || other.right <= bounds.left || bounds.bottom <= other.top || other.bottom <= bounds.top;
                            assert!(apart || is_scroll_bar(*target) || is_scroll_bar(*other_target), "{wanted}: {target:?} overlaps {other_target:?}");
                        }
                    }
                    if matches!(answer, Prefill::Unit { .. }) {
                        let density = bounds_of(&view, ConverterTarget::Dpi);
                        assert!(density.right <= bounds_of(&view, ConverterTarget::Copy).left, "{wanted}: left of Copy");
                    } else {
                        let rows = hits.iter().filter(|(_, target)| matches!(target, ConverterTarget::Row(_))).count();
                        assert_eq!(rows, if matches!(answer, Prefill::Colour { .. }) { 6 } else { 4 }, "{wanted}");
                    }
                }
            }
        }
    }
}

const CONTROL: StartModifiers = StartModifiers { shift: false, control: true, alt: false };

#[test]
fn a_focus_the_new_page_lacks_moves_to_its_first_stop_when_control_up_or_down_changes_the_page() {
    let plain = StartModifiers::default();
    // From the Colour page down off the Tools group: the rows are gone.
    let mut view = colour_window("en", BarStyle::Premium);
    press(&mut view, StartKey::Up, CONTROL);
    assert_eq!(view.focus, stop(ConverterTarget::Field(Side::From)));
    type_text(&mut view, "5");
    assert_eq!(texts(&view, 6)[0], "", "no Colour row took the digit");
    assert_eq!(view.converter.as_ref().expect("a converter").model.field(Side::From).text(), "5");
    // From a unit button onto the Colour page: Enter copies, no picker opens.
    let mut view = window("en", BarStyle::Premium);
    view.focus = stop(ConverterTarget::Unit(Side::To));
    for _ in 0..24 {
        press(&mut view, StartKey::Down, CONTROL);
    }
    assert_eq!(view.focus, stop(ConverterTarget::Row(0)));
    assert!(view.converter.as_ref().expect("a converter").picker.is_none());
    assert_eq!(press(&mut view, StartKey::Enter, plain), SettingsAction::Converter(ConverterAction::Copy("#F28C28".to_owned())));
    // From Swap: Enter must not swap hidden units.
    let mut view = window("en", BarStyle::Premium);
    view.focus = stop(ConverterTarget::Swap);
    for _ in 0..24 {
        press(&mut view, StartKey::Down, CONTROL);
    }
    let units = view.converter.as_ref().expect("a converter").model.unit(Side::From);
    press(&mut view, StartKey::Enter, plain);
    assert_eq!(view.converter.as_ref().expect("a converter").model.unit(Side::From), units);
    // From a Colour row the Bases page does not have.
    let mut view = colour_window("en", BarStyle::Premium);
    view.focus = stop(ConverterTarget::Row(4));
    press(&mut view, StartKey::Down, CONTROL);
    assert_eq!(view.focus, stop(ConverterTarget::Row(0)));
    // From the density field onto a page with no pixel.
    let mut view = pixel_window();
    view.focus = stop(ConverterTarget::Dpi);
    press(&mut view, StartKey::Down, CONTROL);
    assert_eq!(view.focus, stop(ConverterTarget::Field(Side::From)));
    type_text(&mut view, "7");
    let state = view.converter.as_ref().expect("a converter");
    assert_eq!((state.model.field(Side::From).text(), state.model.dpi_field().text()), ("7", "96"));
}

#[test]
fn enter_with_the_focus_on_the_rail_copies_nothing_on_a_tools_page() {
    let mut view = colour_window("en", BarStyle::Premium);
    view.focus = stop(ConverterTarget::Rail);
    assert_eq!(press(&mut view, StartKey::Enter, StartModifiers::default()), SettingsAction::None);
}

#[test]
fn control_shift_s_swaps_nothing_off_the_unit_page() {
    let mut view = colour_window("en", BarStyle::Premium);
    let before = view.converter.as_ref().expect("a converter").model.unit(Side::From);
    let chord = ChordKeyEvent { key: ChordKey::Letter(b'S'), control: true, alt: false, shift: true, windows: false, released: false };
    view.field_chord(chord);
    assert_eq!(view.converter.as_ref().expect("a converter").model.unit(Side::From), before);
}

#[test]
fn a_bases_row_takes_only_its_digits_and_the_others_follow_what_is_typed() {
    let mut view = window("en", BarStyle::Premium);
    assert!(view.converter_prefill(&Prefill::Bases { value: 255, base: 2 }));
    assert_eq!(view.focus, stop(ConverterTarget::Row(0)), "the row the number was typed in");
    type_text(&mut view, "1012");
    assert_eq!(view.converter.as_ref().expect("a converter").tools.bases().row(0).text(), "101", "2 is no binary digit");
    assert_eq!(texts(&view, 4), ["101", "5", "5", "5"]);
    view.focus = stop(ConverterTarget::Row(2));
    type_text(&mut view, "18446744073709551616");
    assert_eq!(press(&mut view, StartKey::Enter, StartModifiers::default()), SettingsAction::None, "past 64 bits, nothing to copy");
    press(&mut view, StartKey::SelectAll, StartModifiers::default());
    type_text(&mut view, "5");
    assert_eq!(press(&mut view, StartKey::Enter, StartModifiers::default()), SettingsAction::Converter(ConverterAction::Copy("5".to_owned())));
}

#[test]
fn the_bases_page_choices_answer_the_pointer_and_the_keyboard_and_the_width_shows_only_in_two_s_complement() {
    let device = RenderDevice::new().expect("a render device");
    let plain = StartModifiers::default();
    for (tag, style) in [("en", BarStyle::Premium), ("fr", BarStyle::Console)] {
        let mut view = window(tag, style);
        assert!(view.converter_prefill(&Prefill::Bases { value: 255, base: 10 }));
        draw(&device, &mut view);
        let hits = converter_hits(&view);
        assert_eq!(hits.iter().filter(|(_, target)| matches!(target, ConverterTarget::Mode(_))).count(), 2, "{tag}");
        assert_eq!(hits.iter().filter(|(_, target)| matches!(target, ConverterTarget::Width(_))).count(), 4, "{tag}");
        let (eight, _) = hits.iter().find(|(_, target)| *target == ConverterTarget::Width(0)).expect("8 bits");
        let at = centre(*eight);
        view.on_pointer(StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers: plain, touch: false }, Instant::now());
        view.on_pointer(StartPointerEvent::Released { position: at, button: StartButton::Primary, modifiers: plain }, Instant::now());
        assert_eq!(texts(&view, 4), vec![String::new(); 4], "{tag}: 255 is past 8 bits, nothing to copy");
        let state = view.converter.as_ref().expect("a converter");
        assert_eq!(state.tools.bases().format().width.bits(), 8, "{tag}");
        assert!(state.tools.bases().is_refused(2), "{tag}");
        // Tab reaches the mode choice, Right chooses the minus sign and the width goes.
        view.focus = stop(ConverterTarget::Row(3));
        press(&mut view, StartKey::Tab, plain);
        assert_eq!(view.focus, stop(ConverterTarget::ModeChoice), "{tag}");
        press(&mut view, StartKey::Tab, plain);
        assert_eq!(view.focus, stop(ConverterTarget::WidthChoice), "{tag}");
        press(&mut view, StartKey::Left, plain);
        assert_eq!(view.converter.as_ref().expect("a converter").tools.bases().format().width.bits(), 64, "{tag}: round the list");
        assert_eq!(texts(&view, 4), ["11111111", "377", "255", "FF"], "{tag}: read again at 64 bits");
        press(&mut view, StartKey::Tab, StartModifiers { shift: true, ..plain });
        press(&mut view, StartKey::Right, plain);
        assert!(!view.converter.as_ref().expect("a converter").tools.bases().format().has_width(), "{tag}: the minus sign has no width");
        draw(&device, &mut view);
        assert!(!converter_hits(&view).iter().any(|(_, target)| matches!(target, ConverterTarget::Width(_))), "{tag}: no width in minus sign mode");
        view.focus = stop(ConverterTarget::Row(2));
        press(&mut view, StartKey::SelectAll, plain);
        type_text(&mut view, "-10");
        assert_eq!(texts(&view, 4)[3], "-A", "{tag}");
    }
}

#[test]
fn the_density_field_is_a_stop_and_a_control_only_with_a_pixel_and_a_refused_density_takes_copy_away() {
    let device = RenderDevice::new().expect("a render device");
    let mut plain_window = window("en", BarStyle::Premium);
    draw(&device, &mut plain_window);
    assert!(!converter_hits(&plain_window).iter().any(|(_, target)| *target == ConverterTarget::Dpi), "no pixel, no field");
    let mut view = pixel_window();
    draw(&device, &mut view);
    let hits = converter_hits(&view);
    let (field, _) = hits.iter().find(|(_, target)| *target == ConverterTarget::Dpi).expect("the density field");
    let (copy, _) = hits.iter().find(|(_, target)| *target == ConverterTarget::Copy).expect("Copy");
    assert!(field.right <= copy.left, "left of Copy on its line");
    assert_eq!(view.hit_at(centre(*field)), stop(ConverterTarget::Dpi));
    view.focus = stop(ConverterTarget::Unit(Side::To));
    let plain = StartModifiers::default();
    press(&mut view, StartKey::Tab, plain);
    assert_eq!(view.focus, stop(ConverterTarget::Dpi), "after To's unit, before Copy");
    type_text(&mut view, "144");
    assert_eq!(view.converter.as_ref().expect("a converter").model.field(Side::To).text(), "24");
    press(&mut view, StartKey::Tab, plain);
    assert_eq!(view.focus, stop(ConverterTarget::Copy));
    press(&mut view, StartKey::Tab, StartModifiers { shift: true, ..plain });
    type_text(&mut view, "0");
    draw(&device, &mut view);
    assert!(view.converter.as_ref().expect("a converter").model.is_dpi_refused());
    assert!(!converter_hits(&view).iter().any(|(_, target)| *target == ConverterTarget::Copy), "Copy waits for a density");
    assert_eq!(press(&mut view, StartKey::Enter, plain), SettingsAction::None);
}
