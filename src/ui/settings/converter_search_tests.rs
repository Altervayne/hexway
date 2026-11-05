//! The converter window's search and rail focus where they met the pointer and
//! the other ways into the window: keys that end a search, an answer arriving
//! while one runs, a unit hit leaving two different units, a press that ends
//! off its row, the focus ring after a scroll, and the text staying clear of
//! the clear button.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::converter_window_tests::{FROM_FIELD, centre, converter_hits, draw, press, type_text, window};
use super::target::Target;
use crate::config::BarStyle;
use crate::render::{LogicalPoint, RenderDevice};
use crate::ui::converter::{ConverterTarget, Side};
use crate::ui::start::converter_core::unit_named;
use crate::ui::start::{Prefill, StartButton, StartKey, StartModifiers, StartPointerEvent};

const PLAIN: StartModifiers = StartModifiers { shift: false, control: false, alt: false };
const CONTROL: StartModifiers = StartModifiers { shift: false, control: true, alt: false };

fn searching(view: &super::SettingsView) -> bool {
    view.converter.as_ref().expect("a converter").rail.search.is_active()
}

#[test]
fn control_down_while_searching_ends_the_search() {
    let mut view = window("en", BarStyle::Premium);
    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "mass");
    assert!(searching(&view));
    press(&mut view, StartKey::Down, CONTROL);
    assert!(!searching(&view));
}

#[test]
fn an_answer_arriving_while_a_search_runs_empties_it() {
    let mut view = window("en", BarStyle::Premium);
    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "ang");
    let kg = unit_named("kg").expect("kg");
    let prefill = Prefill::Unit { category: kg.category(), from: kg, to: unit_named("lb"), value: 2.0, dpi: None };
    assert!(view.converter_prefill(&prefill));
    assert!(!searching(&view));
    assert_eq!(view.focus, Some(FROM_FIELD));
}

#[test]
fn a_unit_hit_never_leaves_the_same_unit_in_both_rows() {
    for query in ["km", "mi", "mile", "kilometre", "kg", "lb", "min", "h"] {
        let mut view = window("en", BarStyle::Premium);
        press(&mut view, StartKey::Find, CONTROL);
        type_text(&mut view, query);
        let model = &view.converter.as_ref().expect("a converter").model;
        assert_ne!(model.unit(Side::From), model.unit(Side::To), "{query}");
    }
}

#[test]
fn tab_into_the_rail_after_a_scroll_brings_the_kind_shown_into_view() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    draw(&device, &mut view);
    let length = unit_named("km").expect("km").category();
    let drawn = |view: &super::SettingsView| converter_hits(view).iter().any(|(_, target)| *target == ConverterTarget::Category(length));
    assert!(drawn(&view));
    let at = LogicalPoint { x: 60.0, y: 200.0 };
    view.on_pointer(StartPointerEvent::Moved { position: at }, Instant::now());
    view.on_pointer(StartPointerEvent::Wheel { delta: -1200, control: false }, Instant::now());
    draw(&device, &mut view);
    assert!(!drawn(&view), "Length scrolled away");
    press(&mut view, StartKey::Find, CONTROL);
    press(&mut view, StartKey::Tab, PLAIN);
    assert_eq!(view.focus, Some(Target::Converter(ConverterTarget::Rail)));
    draw(&device, &mut view);
    assert!(drawn(&view), "the focused row shows");
}

#[test]
fn a_press_on_a_row_or_a_hit_released_elsewhere_leaves_the_focus_on_a_stop() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    draw(&device, &mut view);
    let mass = unit_named("kg").expect("kg").category();
    let row = converter_hits(&view).into_iter().find(|(_, target)| *target == ConverterTarget::Category(mass)).expect("a row").0;
    let away = LogicalPoint { x: 400.0, y: 380.0 };
    let modifiers = PLAIN;
    let at = centre(row);
    view.on_pointer(StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers, touch: false }, Instant::now());
    view.on_pointer(StartPointerEvent::Released { position: away, button: StartButton::Primary, modifiers }, Instant::now());
    assert_eq!(view.focus, Some(Target::Converter(ConverterTarget::Rail)));
    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "reaumur");
    draw(&device, &mut view);
    let hit = converter_hits(&view).into_iter().find(|(_, target)| matches!(target, ConverterTarget::Hit(_))).expect("a hit").0;
    let at = centre(hit);
    view.on_pointer(StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers, touch: false }, Instant::now());
    view.on_pointer(StartPointerEvent::Released { position: away, button: StartButton::Primary, modifiers }, Instant::now());
    assert_eq!(view.focus, Some(Target::Converter(ConverterTarget::Search)));
    type_text(&mut view, "x");
    assert!(view.converter.as_ref().expect("a converter").rail.search.field().text().ends_with('x'), "typing still lands");
}

#[test]
fn long_search_text_and_its_caret_stop_before_the_clear_button() {
    let device = RenderDevice::new().expect("a render device");
    for style in [BarStyle::Premium, BarStyle::Console] {
        let mut view = window("en", style);
        press(&mut view, StartKey::Find, CONTROL);
        type_text(&mut view, "wwwwwwwwwwwwwwwwwwwwwwww");
        draw(&device, &mut view);
        let clear = converter_hits(&view).into_iter().find(|(_, target)| *target == ConverterTarget::SearchClear).expect("clear").0;
        let caret = view.caret().expect("the caret");
        assert!(caret.right <= clear.left, "{style:?} caret {caret:?} under the button {clear:?}");
    }
}
