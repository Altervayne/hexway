//! The converter window's rail as the settings view drives it: the Tab order
//! through the search box and the rail, Ctrl+F, Ctrl+Up and Down, Home and End,
//! the page following the search as it is typed, Enter and Esc in it, a click
//! on a row, the wheel, and a kind keeping the units it last showed.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::converter_window_tests::{FROM_FIELD, centre, converter_hits, draw, field_text, is_scroll_bar, press, shown_tool, type_text, window};
use super::outcome::{CaptionCommand, SettingsAction};
use super::target::Target;
use super::SettingsView;
use crate::config::BarStyle;
use crate::render::{LogicalPoint, LogicalSize, RenderDevice};
use crate::ui::converter::{ConverterTarget, Side, Tool, rail_column};
use crate::ui::start::converter_core::unit_named;
use crate::ui::start::{StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};

const PLAIN: StartModifiers = StartModifiers { shift: false, control: false, alt: false };
const CONTROL: StartModifiers = StartModifiers { shift: false, control: true, alt: false };

fn stop(target: ConverterTarget) -> Option<Target> {
    Some(Target::Converter(target))
}

fn from_unit(view: &SettingsView) -> &'static str {
    view.converter.as_ref().expect("a converter").model.unit(Side::From).id()
}

fn kind_of(view: &SettingsView) -> &'static str {
    let first = view.converter.as_ref().expect("a converter").model.unit(Side::From);
    ["km", "m2", "l", "kg", "c", "kmh", "h", "gb", "mpg_us", "kcal", "kw", "bar", "newton", "deg", "mhz", "mah", "msv", "gy", "bq", "roentgen", "cd", "nit", "lux", "lm"]
        .into_iter()
        .find(|id| unit_named(id).is_some_and(|unit| unit.category() == first.category()))
        .expect("a listed kind")
}

fn category(view: &SettingsView) -> crate::ui::start::converter_core::CategoryRef {
    view.converter.as_ref().expect("a converter").model.category()
}

fn click(view: &mut SettingsView, at: LogicalPoint) {
    let modifiers = PLAIN;
    view.on_pointer(StartPointerEvent::Moved { position: at }, Instant::now());
    view.on_pointer(StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers, touch: false }, Instant::now());
    view.on_pointer(StartPointerEvent::Released { position: at, button: StartButton::Primary, modifiers }, Instant::now());
}

#[test]
fn tab_walks_the_search_box_the_rail_then_the_rows_round_the_window() {
    let mut view = window("en", BarStyle::Premium);
    view.focus = stop(ConverterTarget::Search);
    let mut walked = Vec::new();
    for _ in 0..8 {
        press(&mut view, StartKey::Tab, PLAIN);
        walked.push(view.focus);
    }
    assert_eq!(
        walked,
        [
            stop(ConverterTarget::Rail),
            Some(FROM_FIELD),
            stop(ConverterTarget::Unit(Side::From)),
            stop(ConverterTarget::Swap),
            stop(ConverterTarget::Field(Side::To)),
            stop(ConverterTarget::Unit(Side::To)),
            stop(ConverterTarget::Copy),
            stop(ConverterTarget::Search),
        ]
    );
    press(&mut view, StartKey::Tab, StartModifiers { shift: true, ..PLAIN });
    assert_eq!(view.focus, stop(ConverterTarget::Copy), "Shift+Tab goes back round");
}

#[test]
fn control_f_takes_the_search_box_with_its_text_selected_and_typing_replaces_it() {
    let mut view = window("en", BarStyle::Premium);
    press(&mut view, StartKey::Find, CONTROL);
    assert_eq!(view.focus, stop(ConverterTarget::Search));
    type_text(&mut view, "mass");
    press(&mut view, StartKey::Find, CONTROL);
    let state = view.converter.as_ref().expect("a converter");
    assert!(state.rail.search.field().selects_all(), "the text is selected");
    type_text(&mut view, "area");
    assert_eq!(view.converter.as_ref().expect("a converter").rail.search.field().text(), "area");
}

#[test]
fn control_up_and_down_step_the_kinds_from_a_field_and_stop_at_the_ends() {
    let mut view = window("en", BarStyle::Premium);
    assert_eq!(kind_of(&view), "km");
    press(&mut view, StartKey::Up, CONTROL);
    assert_eq!(kind_of(&view), "km", "already first");
    press(&mut view, StartKey::Down, CONTROL);
    assert_eq!((kind_of(&view), view.focus), ("m2", Some(FROM_FIELD)), "the focus stays in the field");
    assert_eq!((field_text(&view, Side::From), field_text(&view, Side::To)), ("1".to_owned(), "10.7639".to_owned()));
    for _ in 0..40 {
        press(&mut view, StartKey::Down, CONTROL);
    }
    assert_eq!(kind_of(&view), "lm", "the last kind");
    assert_eq!(shown_tool(&view), Some(Tool::Bases), "and the Tools pages after it, the last row of the rail");
}

#[test]
fn home_and_end_and_the_arrows_move_in_the_rail_and_the_page_follows() {
    let mut view = window("en", BarStyle::Premium);
    view.focus = stop(ConverterTarget::Rail);
    press(&mut view, StartKey::End, PLAIN);
    assert_eq!(shown_tool(&view), Some(Tool::Bases), "the last row is a page of the Tools group");
    press(&mut view, StartKey::Up, PLAIN);
    assert_eq!(shown_tool(&view), Some(Tool::Colour));
    press(&mut view, StartKey::Up, PLAIN);
    assert_eq!((shown_tool(&view), kind_of(&view)), (None, "lm"));
    press(&mut view, StartKey::Up, PLAIN);
    assert_eq!(kind_of(&view), "lux");
    press(&mut view, StartKey::Home, PLAIN);
    assert_eq!(kind_of(&view), "km");
    press(&mut view, StartKey::Down, PLAIN);
    assert_eq!(kind_of(&view), "m2");
    assert_eq!(view.focus, stop(ConverterTarget::Rail), "the rail keeps the focus");
    view.focus = Some(FROM_FIELD);
    press(&mut view, StartKey::End, PLAIN);
    assert_eq!(kind_of(&view), "m2", "End in a field moves its caret, not the kind");
}

#[test]
fn a_unit_hit_sets_the_kind_and_from_as_it_is_typed_and_the_value_stays() {
    let mut view = window("en", BarStyle::Premium);
    type_text(&mut view, "5");
    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "reaumur");
    assert_eq!(from_unit(&view), "reaumur");
    assert_eq!(kind_of(&view), "c", "Temperature");
    assert_eq!(field_text(&view, Side::From), "5", "the typed number stays");
    assert_eq!(view.focus, stop(ConverterTarget::Search), "the focus stays in the box");
}

#[test]
fn the_first_letter_of_a_unit_does_not_move_the_page_and_a_kind_does() {
    let mut view = window("en", BarStyle::Premium);
    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "z");
    assert_eq!(from_unit(&view), "km", "a unit hit waits for a second character");
    let before = category(&view);
    type_text(&mut view, "q");
    assert_eq!((from_unit(&view), category(&view)), ("km", before), "no match leaves the page");
    let mut kinds = window("fr", BarStyle::Premium);
    press(&mut kinds, StartKey::Find, CONTROL);
    type_text(&mut kinds, "energie");
    assert_eq!(kind_of(&kinds), "kcal", "a kind is followed, accent-blind");
}

#[test]
fn enter_takes_the_hit_clears_the_search_and_lands_in_from_and_escape_empties_it_before_closing() {
    let mut view = window("en", BarStyle::Premium);
    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "banana");
    press(&mut view, StartKey::Enter, PLAIN);
    assert_eq!((from_unit(&view), view.focus), ("banana", Some(FROM_FIELD)));
    assert!(!view.converter.as_ref().expect("a converter").rail.search.is_active());
    assert!(view.converter.as_ref().expect("a converter").model.field(Side::From).selects_all());

    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "mass");
    assert_eq!(press(&mut view, StartKey::Escape, PLAIN), SettingsAction::None, "the first Esc empties the box");
    assert!(!view.converter.as_ref().expect("a converter").rail.search.is_active());
    assert_eq!(press(&mut view, StartKey::Escape, PLAIN), SettingsAction::Caption(CaptionCommand::Close));
}

#[test]
fn the_arrows_in_the_search_box_move_over_the_hits_and_the_page_follows() {
    let mut view = window("en", BarStyle::Premium);
    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "ang");
    assert_eq!(kind_of(&view), "deg", "the kind Angle first");
    press(&mut view, StartKey::Down, PLAIN);
    let moved = view.converter.as_ref().expect("a converter").rail.search.field().text().to_owned();
    assert_eq!(moved, "ang", "the text stays");
    assert_eq!(view.focus, stop(ConverterTarget::Search), "the arrows stay in the box");
    for _ in 0..30 {
        press(&mut view, StartKey::Up, PLAIN);
    }
    assert_eq!(kind_of(&view), "deg", "back to the first hit");
    view.focus = stop(ConverterTarget::Search);
    press(&mut view, StartKey::Escape, PLAIN);
    press(&mut view, StartKey::Down, PLAIN);
    assert_eq!(view.focus, stop(ConverterTarget::Rail), "Down from an empty box goes to the rail");
}

#[test]
fn a_kind_keeps_the_units_it_last_showed_and_a_click_on_a_row_selects_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Console);
    view.converter.as_mut().expect("a converter").model.step_unit(Side::From, 1, view.catalog);
    let stepped = from_unit(&view);
    assert_ne!(stepped, "km");
    draw(&device, &mut view);
    let hits = converter_hits(&view);
    let row = |id: &str| {
        let kind = unit_named(id).expect(id).category();
        hits.iter().find(|(_, target)| *target == ConverterTarget::Category(kind)).map(|(bounds, _)| *bounds).expect("a row")
    };
    click(&mut view, centre(row("kg")));
    assert_eq!((kind_of(&view), view.focus), ("kg", stop(ConverterTarget::Rail)));
    draw(&device, &mut view);
    let hits = converter_hits(&view);
    let back = hits.iter().find(|(_, target)| *target == ConverterTarget::Category(unit_named("km").expect("km").category())).expect("Length");
    click(&mut view, centre(back.0));
    assert_eq!(from_unit(&view), stepped, "Length comes back with its last pair");
}

#[test]
fn a_hit_row_and_the_clear_button_answer_the_pointer() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("fr", BarStyle::Premium);
    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "reaumur");
    draw(&device, &mut view);
    let hits = converter_hits(&view);
    assert!(hits.iter().any(|(_, target)| matches!(target, ConverterTarget::Hit(_))), "a hit row");
    let clear = hits.iter().find(|(_, target)| *target == ConverterTarget::SearchClear).expect("the clear button").0;
    click(&mut view, centre(clear));
    assert!(!view.converter.as_ref().expect("a converter").rail.search.is_active());
    assert_eq!(view.focus, stop(ConverterTarget::Search));
    type_text(&mut view, "kilo");
    draw(&device, &mut view);
    let hit = converter_hits(&view).into_iter().find(|(_, target)| *target == ConverterTarget::Hit(0)).expect("the first hit").0;
    click(&mut view, centre(hit));
    assert!(!view.converter.as_ref().expect("a converter").rail.search.is_active(), "a click takes the hit and ends the search");
    assert_eq!(view.focus, Some(FROM_FIELD));
}

#[test]
fn the_wheel_scrolls_the_rail_only_over_the_rail_and_the_selection_stays_in_view_after_a_jump() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    draw(&device, &mut view);
    let first = |view: &SettingsView| {
        let kind = unit_named("km").expect("km").category();
        converter_hits(view).into_iter().find(|(_, target)| *target == ConverterTarget::Category(kind)).map(|(bounds, _)| bounds.top)
    };
    let top = first(&view).expect("Length is drawn");
    let wheel = |view: &mut SettingsView, x: f32, delta: i32| {
        view.on_pointer(StartPointerEvent::Moved { position: LogicalPoint { x, y: 200.0 } }, Instant::now());
        view.on_pointer(StartPointerEvent::Wheel { delta, control: false }, Instant::now());
    };
    wheel(&mut view, 300.0, -120);
    draw(&device, &mut view);
    assert_eq!(first(&view), Some(top), "a wheel over the page leaves the rail");
    wheel(&mut view, 60.0, -120);
    draw(&device, &mut view);
    assert!(first(&view).is_none_or(|moved| moved < top), "a wheel over the rail scrolls it");
    assert!(rail_column(LogicalSize { width: 560.0, height: 400.0 }).contains(LogicalPoint { x: 60.0, y: 200.0 }));
    press(&mut view, StartKey::Down, CONTROL);
    for _ in 0..30 {
        press(&mut view, StartKey::Down, CONTROL);
    }
    draw(&device, &mut view);
    let last = unit_named("lm").expect("lm").category();
    let shown = converter_hits(&view).into_iter().find(|(_, target)| *target == ConverterTarget::Category(last)).expect("the last kind is in view").0;
    assert!(shown.top >= 84.0 && shown.bottom <= 400.0, "{shown:?}");
}

#[test]
fn the_rail_draws_with_a_search_running_in_both_languages_and_styles() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for query in ["", "m", "ang", "zzq"] {
                let mut view = window(tag, style);
                press(&mut view, StartKey::Find, CONTROL);
                type_text(&mut view, query);
                press(&mut view, StartKey::Tab, PLAIN);
                view.on_key(StartKeyEvent::Pressed { key: StartKey::Down, modifiers: PLAIN, repeat: false }, Instant::now());
                draw(&device, &mut view);
                let hits = converter_hits(&view);
                let whole = rail_column(LogicalSize { width: 560.0, height: 400.0 });
                for (bounds, target) in &hits {
                    if matches!(target, ConverterTarget::Category(_) | ConverterTarget::Hit(_) | ConverterTarget::Search | ConverterTarget::SearchClear) {
                        assert!(bounds.left >= whole.left && bounds.right <= whole.right && bounds.top >= whole.top && bounds.bottom <= whole.bottom, "{tag} {style:?} {query:?} {target:?} {bounds:?}");
                    }
                }
                for (index, (bounds, target)) in hits.iter().enumerate() {
                    for (other, other_target) in &hits[index + 1..] {
                        // The clear button sits on the box, and a thumb and its track
                        // on the rows; each answers first.
                        if [*target, *other_target].iter().any(|hit| *hit == ConverterTarget::Search || is_scroll_bar(*hit)) {
                            continue;
                        }
                        let apart = bounds.right <= other.left || other.right <= bounds.left || bounds.bottom <= other.top || other.bottom <= bounds.top;
                        assert!(apart, "{tag} {query:?} {target:?} overlaps {other_target:?}");
                    }
                }
            }
        }
    }
}
