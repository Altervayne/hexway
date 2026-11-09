//! The converter window as the settings view draws and drives it: every
//! control inside the window and found where it is drawn, in both languages
//! and both styles; typing, Tab, Enter, Esc and Ctrl+Shift+S; a press on a
//! field; Keep on top; an answer arriving while the window is open.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::capture::{ChordKey, ChordKeyEvent};
use super::outcome::{CaptionCommand, SettingsAction};
use super::target::Target;
use super::{ConverterAction, SettingsPainter, SettingsView, test_model};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, LogicalPoint, LogicalRect, LogicalSize, RenderDevice};
use crate::ui::converter::{ConverterMemory, ConverterTarget, Side};
use crate::ui::start::converter_core::unit_named;
use crate::ui::start::{Prefill, StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};

pub(super) const FROM_FIELD: Target = Target::Converter(ConverterTarget::Field(Side::From));
const TO_FIELD: Target = Target::Converter(ConverterTarget::Field(Side::To));

/// The window the tests below drive: the minimum width at the full height,
/// 560 x 400, where the places they name are. Other sizes are `sized_to`.
const TEST_SIZE: LogicalSize = LogicalSize { width: 560.0, height: 400.0 };

pub(super) fn window(tag: &str, style: BarStyle) -> SettingsView {
    let catalog = Catalog::bundled(tag).expect("a bundled catalog");
    let mut view = SettingsView::converter_window(test_model::model(), style, catalog, (ConverterMemory::default(), None));
    view.set_size(TEST_SIZE);
    view
}

pub(super) fn draw(device: &RenderDevice, view: &mut SettingsView) {
    let palette = Palette::CORRIDOR;
    device
        .draw_pixels(560, 400, |context| SettingsPainter { view, palette: &palette }.paint_base(context))
        .expect("drawn");
}

pub(super) fn converter_hits(view: &SettingsView) -> Vec<(LogicalRect, ConverterTarget)> {
    view.hits
        .iter()
        .filter_map(|(bounds, target)| match target {
            Target::Converter(converter) => Some((*bounds, *converter)),
            _ => None,
        })
        .collect()
}

/// Whether `target` is a scroll thumb or its track, which lie over the rows
/// beside them and answer before them.
pub(super) fn is_scroll_bar(target: ConverterTarget) -> bool {
    matches!(target, ConverterTarget::Thumb(_) | ConverterTarget::Track(_))
}

pub(super) fn centre(bounds: LogicalRect) -> LogicalPoint {
    LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 }
}

pub(super) fn press(view: &mut SettingsView, key: StartKey, modifiers: StartModifiers) -> SettingsAction {
    view.on_key(StartKeyEvent::Pressed { key, modifiers, repeat: false }, Instant::now()).action
}

pub(super) fn type_text(view: &mut SettingsView, text: &str) {
    for character in text.chars() {
        view.on_key(StartKeyEvent::Character(character), Instant::now());
    }
}

pub(super) fn field_text(view: &SettingsView, side: Side) -> String {
    view.converter.as_ref().expect("a converter").model.field(side).text().to_owned()
}

/// The Tools page showing in place of the unit page, if one does.
pub(super) fn shown_tool(view: &SettingsView) -> Option<crate::ui::converter::Tool> {
    view.converter.as_ref().expect("a converter").tools.shown()
}

#[test]
fn every_control_lies_inside_the_window_apart_from_the_others_and_answers_where_it_is_drawn() {
    let device = RenderDevice::new().expect("a render device");
    let whole = LogicalRect { left: 0.0, top: 0.0, right: TEST_SIZE.width, bottom: TEST_SIZE.height };
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            let mut view = window(tag, style);
            draw(&device, &mut view);
            let hits = converter_hits(&view);
            let expected = [
                ConverterTarget::Pin,
                ConverterTarget::Field(Side::From),
                ConverterTarget::Unit(Side::From),
                ConverterTarget::Swap,
                ConverterTarget::Field(Side::To),
                ConverterTarget::Unit(Side::To),
                ConverterTarget::Copy,
            ];
            for target in expected {
                let (bounds, _) = hits.iter().find(|(_, hit)| *hit == target).unwrap_or_else(|| panic!("{tag} {target:?}"));
                let inside = bounds.left >= whole.left && bounds.right <= whole.right && bounds.bottom <= whole.bottom;
                assert!(inside && bounds.top >= 0.0, "{tag} {style:?} {target:?} at {bounds:?}");
                assert_eq!(view.hit_at(centre(*bounds)), Some(Target::Converter(target)), "{tag} {style:?} {target:?}");
            }
            for (index, (bounds, target)) in hits.iter().enumerate() {
                for (other, other_target) in &hits[index + 1..] {
                    if is_scroll_bar(*target) || is_scroll_bar(*other_target) {
                        continue;
                    }
                    let apart = bounds.right <= other.left || other.right <= bounds.left || bounds.bottom <= other.top || other.bottom <= bounds.top;
                    assert!(apart, "{tag} {target:?} overlaps {other_target:?}");
                }
            }
            assert!(view.caret().is_some(), "{tag}: From has the focus and its caret");
        }
    }
}

#[test]
fn typing_converts_tab_walks_the_stops_and_a_field_taken_by_tab_is_replaced_by_typing() {
    let mut view = window("en", BarStyle::Premium);
    type_text(&mut view, "5");
    assert_eq!((field_text(&view, Side::From), field_text(&view, Side::To)), ("5".to_owned(), "3.10686".to_owned()));
    let plain = StartModifiers::default();
    let mut walked = Vec::new();
    for _ in 0..6 {
        press(&mut view, StartKey::Tab, plain);
        walked.push(view.focus);
    }
    let stop = |target| Some(Target::Converter(target));
    assert_eq!(
        walked,
        [
            stop(ConverterTarget::Unit(Side::From)),
            stop(ConverterTarget::Swap),
            Some(TO_FIELD),
            stop(ConverterTarget::Unit(Side::To)),
            stop(ConverterTarget::Copy),
            stop(ConverterTarget::Search),
        ]
    );
    press(&mut view, StartKey::Tab, StartModifiers { shift: true, ..plain });
    assert_eq!(view.focus, stop(ConverterTarget::Copy), "Shift+Tab goes back round");
    view.focus = Some(FROM_FIELD);
    press(&mut view, StartKey::Tab, plain);
    press(&mut view, StartKey::Tab, plain);
    press(&mut view, StartKey::Tab, plain);
    type_text(&mut view, "10");
    assert_eq!((field_text(&view, Side::From), field_text(&view, Side::To)), ("16.0934".to_owned(), "10".to_owned()));
}

#[test]
fn enter_copies_with_the_check_escape_closes_and_control_shift_s_swaps() {
    let mut view = window("fr", BarStyle::Console);
    type_text(&mut view, "1,5");
    let plain = StartModifiers::default();
    let now = Instant::now();
    assert_eq!(press(&mut view, StartKey::Enter, plain), SettingsAction::Converter(ConverterAction::Copy("0,932057 mi".to_owned())));
    assert_eq!(view.converter_copied_flash(now), Some(true), "the check shows");
    assert_eq!(view.converter_copied_flash(now + Duration::from_millis(1300)), Some(false), "and goes");
    assert_eq!(view.converter_copied_flash(now + Duration::from_millis(1400)), None);
    let chord = ChordKeyEvent { key: ChordKey::Letter(b'S'), control: true, alt: false, shift: true, windows: false, released: false };
    view.field_chord(chord);
    assert_eq!((field_text(&view, Side::From), field_text(&view, Side::To)), ("0,932057".to_owned(), "1,5".to_owned()));
    assert_eq!(press(&mut view, StartKey::Escape, plain), SettingsAction::Caption(CaptionCommand::Close));
}

#[test]
fn text_that_is_not_a_number_dims_copy_and_takes_it_out_of_the_tab_order() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    type_text(&mut view, "abc");
    assert_eq!(field_text(&view, Side::To), "-");
    assert_eq!(press(&mut view, StartKey::Enter, StartModifiers::default()), SettingsAction::None);
    draw(&device, &mut view);
    assert!(!converter_hits(&view).iter().any(|(_, target)| *target == ConverterTarget::Copy), "Copy takes no click");
    view.focus = Some(Target::Converter(ConverterTarget::Unit(Side::To)));
    press(&mut view, StartKey::Tab, StartModifiers::default());
    assert_eq!(view.focus, Some(Target::Converter(ConverterTarget::Search)), "past the last stop, round to the search box");
}

#[test]
fn a_press_on_a_field_takes_the_focus_there_and_the_text_cursor_shows_over_both() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    draw(&device, &mut view);
    let to = converter_hits(&view).into_iter().find(|(_, target)| *target == ConverterTarget::Field(Side::To)).expect("To").0;
    let from = converter_hits(&view).into_iter().find(|(_, target)| *target == ConverterTarget::Field(Side::From)).expect("From").0;
    assert!(view.takes_text_at(centre(to)) && view.takes_text_at(centre(from)));
    let at = LogicalPoint { x: to.right - 4.0, y: centre(to).y };
    let pressed = StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers: StartModifiers::default(), touch: false };
    view.on_pointer(pressed, Instant::now());
    view.on_pointer(StartPointerEvent::Released { position: at, button: StartButton::Primary, modifiers: StartModifiers::default() }, Instant::now());
    assert_eq!(view.focus, Some(TO_FIELD));
    let field = view.converter.as_ref().expect("a converter").model.field(Side::To).clone();
    assert_eq!(field.caret(), field.length(), "the caret where the press landed, past the text");
    assert_eq!(field.selection(), None);
}

#[test]
fn keep_on_top_toggles_and_an_answer_while_open_fills_the_fields_from_from() {
    let mut view = window("en", BarStyle::Premium);
    let now = Instant::now();
    let pin = Target::Converter(ConverterTarget::Pin);
    assert_eq!(view.activate(pin, now).action, SettingsAction::Converter(ConverterAction::KeepOnTop(true)));
    assert_eq!(view.activate(pin, now).action, SettingsAction::Converter(ConverterAction::KeepOnTop(false)));
    view.focus = Some(TO_FIELD);
    let kg = unit_named("kg").expect("kg");
    let prefill = Prefill::Unit { category: kg.category(), from: kg, to: unit_named("lb"), value: 2.0, dpi: None };
    assert!(view.converter_prefill(&prefill));
    assert_eq!(view.focus, Some(FROM_FIELD));
    assert_eq!((field_text(&view, Side::From), field_text(&view, Side::To)), ("2".to_owned(), "4.40925".to_owned()));
    assert!(view.converter_prefill(&Prefill::Bases { value: 255, base: 16 }), "a number opens its own page");
    assert_eq!(view.focus, Some(Target::Converter(ConverterTarget::Row(3))));
    let memory = view.converter_memory().expect("a memory");
    let reopened = SettingsView::converter_window(test_model::model(), BarStyle::Premium, Catalog::english(), (memory, None));
    assert_eq!(field_text(&reopened, Side::To), "2.20462", "the last kind and units, from one");
}
