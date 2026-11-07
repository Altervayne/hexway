//! The unit picker in the converter window as the settings view drives it, at
//! the full height and the minimum, at 100, 150 and 250 percent, in both
//! languages and both styles: the sheet opening over the page and every line
//! answering where it is drawn, a pick, the keys and Esc's layers, type-to-jump
//! and its chip, the wheel only while open, a press off the sheet, and the
//! tips of Swap and of a unit's line.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::converter_window_tests::{FROM_FIELD, centre, converter_hits, press, type_text, window};
use super::outcome::{CaptionCommand, SettingsAction};
use super::target::Target;
use super::{ConverterAction, SettingsPainter, SettingsView};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, LogicalPoint, LogicalRect, LogicalSize, RenderDevice};
use crate::ui::converter::{ConverterTarget, ConverterTipOwner, Side};
use crate::ui::start::converter_core::{UnitRef, unit_named, units_of};
use crate::ui::start::{StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};

pub(super) const PLAIN: StartModifiers = StartModifiers { shift: false, control: false, alt: false };
const CONTROL: StartModifiers = StartModifiers { shift: false, control: true, alt: false };

fn unit(id: &str) -> UnitRef {
    unit_named(id).unwrap_or_else(|| panic!("no unit {id}"))
}

pub(super) fn stop(target: ConverterTarget) -> Option<Target> {
    Some(Target::Converter(target))
}

/// A view of the window `height` tall.
pub(super) fn sized(tag: &str, style: BarStyle, height: f32) -> SettingsView {
    sized_to(tag, style, LogicalSize { width: 560.0, height })
}

/// A view of the window at `size`.
pub(super) fn sized_to(tag: &str, style: BarStyle, size: LogicalSize) -> SettingsView {
    let mut view = window(tag, style);
    view.set_size(size);
    view
}

/// Draw the view at `percent` of the usual scale.
pub(super) fn draw_at(device: &RenderDevice, view: &mut SettingsView, percent: u32) {
    let palette = Palette::CORRIDOR;
    let width = (view.size.width * percent as f32 / 100.0) as u32;
    device
        .draw_pixels(width, 96 * percent / 100, |context| SettingsPainter { view, palette: &palette }.paint_base(context))
        .expect("drawn");
}

pub(super) fn bounds_of(view: &SettingsView, target: ConverterTarget) -> LogicalRect {
    converter_hits(view).into_iter().find(|(_, hit)| *hit == target).unwrap_or_else(|| panic!("{target:?} not drawn")).0
}

pub(super) fn picker_lines(view: &SettingsView) -> Vec<(LogicalRect, UnitRef)> {
    converter_hits(view)
        .into_iter()
        .filter_map(|(bounds, target)| match target {
            ConverterTarget::Picker(unit) => Some((bounds, unit)),
            _ => None,
        })
        .collect()
}

pub(super) fn pointer(view: &mut SettingsView, event: StartPointerEvent) -> bool {
    view.on_pointer(event, Instant::now()).redraw
}

fn click(view: &mut SettingsView, at: LogicalPoint) {
    pointer(view, StartPointerEvent::Moved { position: at });
    pointer(view, StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers: PLAIN, touch: false });
    pointer(view, StartPointerEvent::Released { position: at, button: StartButton::Primary, modifiers: PLAIN });
}

/// Open `side`'s picker with a click on its unit button, and draw it.
pub(super) fn open_picker(device: &RenderDevice, view: &mut SettingsView, side: Side, percent: u32) {
    draw_at(device, view, percent);
    click(view, centre(bounds_of(view, ConverterTarget::Unit(side))));
    assert_eq!(view.converter.as_ref().and_then(|state| state.picker_side()), Some(side));
    draw_at(device, view, percent);
}

pub(super) fn unit_of(view: &SettingsView, side: Side) -> UnitRef {
    view.converter.as_ref().expect("a converter").model.unit(side)
}

pub(super) fn picker_open(view: &SettingsView) -> bool {
    view.converter.as_ref().is_some_and(|state| state.picker_side().is_some())
}

#[test]
fn a_click_on_a_unit_button_opens_the_sheet_and_every_line_answers_where_it_is_drawn() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for (height, percent) in [(400.0, 100), (360.0, 100), (360.0, 150), (400.0, 250), (360.0, 250)] {
                let mut view = sized(tag, style, height);
                draw_at(&device, &mut view, percent);
                let buttons = [Side::From, Side::To].map(|side| bounds_of(&view, ConverterTarget::Unit(side)));
                let wanted = format!("{tag} {style:?} {height} at {percent}");
                open_picker(&device, &mut view, Side::From, percent);
                let sheet = bounds_of(&view, ConverterTarget::PickerSheet);
                assert_eq!((sheet.left, sheet.top, sheet.right, sheet.bottom), (248.0, 52.0, 540.0, height - 8.0), "{wanted}");
                let lines = picker_lines(&view);
                assert!(lines.len() >= 6, "{wanted}: {} lines", lines.len());
                for (index, (bounds, unit)) in lines.iter().enumerate() {
                    assert!(bounds.left >= sheet.left && bounds.right <= sheet.right, "{wanted}: {} across", unit.id());
                    assert!(bounds.top >= sheet.top && bounds.bottom <= sheet.bottom, "{wanted}: {} down", unit.id());
                    assert_eq!(view.hit_at(centre(*bounds)), stop(ConverterTarget::Picker(*unit)), "{wanted}: {}", unit.id());
                    let others = lines[index + 1..].iter().all(|(other, _)| other.bottom <= bounds.top || bounds.bottom <= other.top);
                    assert!(others, "{wanted}: {} overlaps", unit.id());
                }
                assert!(lines.iter().any(|(_, unit)| *unit == unit_of(&view, Side::From)), "{wanted}: the unit shown is in view");
                for button in buttons {
                    let under = view.hit_at(centre(button));
                    let on_sheet = matches!(under, Some(Target::Converter(ConverterTarget::Picker(_) | ConverterTarget::PickerSheet)));
                    assert!(on_sheet, "{wanted}: a button under the sheet answered as {under:?}");
                }
            }
        }
    }
}

#[test]
fn a_line_clicked_is_shown_at_once_keeps_the_number_and_closes_the_sheet_with_the_focus_on_its_button() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 400.0);
    draw_at(&device, &mut view, 100);
    open_picker(&device, &mut view, Side::To, 100);
    let (bounds, picked) = picker_lines(&view).into_iter().find(|(_, listed)| *listed == unit("ft")).expect("feet in view");
    click(&mut view, centre(bounds));
    assert!(!picker_open(&view));
    assert_eq!(unit_of(&view, Side::To), picked);
    assert_eq!(view.focus, stop(ConverterTarget::Unit(Side::To)));
    let texts = view.converter.as_ref().map(|state| (state.model.field(Side::From).text().to_owned(), state.model.field(Side::To).text().to_owned()));
    assert_eq!(texts, Some(("1".to_owned(), "3280.84".to_owned())), "1 km is 3280.84 ft");
}

#[test]
fn enter_opens_the_arrows_move_enter_takes_and_escape_closes_the_picker_then_the_search_then_the_window() {
    let mut view = window("en", BarStyle::Premium);
    view.focus = stop(ConverterTarget::Unit(Side::From));
    assert_eq!(press(&mut view, StartKey::Enter, PLAIN), SettingsAction::None);
    assert!(picker_open(&view), "Enter on the button opens it");
    let listed = units_of(unit("km").category());
    let at = listed.iter().position(|unit| *unit == unit_of(&view, Side::From)).expect("listed");
    press(&mut view, StartKey::Down, PLAIN);
    press(&mut view, StartKey::Enter, PLAIN);
    assert!(!picker_open(&view));
    assert_eq!(unit_of(&view, Side::From), listed[at + 1], "Down then Enter takes the next unit");
    assert_eq!(view.focus, stop(ConverterTarget::Unit(Side::From)));

    press(&mut view, StartKey::Find, CONTROL);
    type_text(&mut view, "mass");
    view.focus = stop(ConverterTarget::Unit(Side::To));
    press(&mut view, StartKey::Enter, PLAIN);
    assert!(picker_open(&view));
    assert_eq!(press(&mut view, StartKey::Escape, PLAIN), SettingsAction::None);
    let search = |view: &SettingsView| view.converter.as_ref().expect("a converter").rail.search.field().text().to_owned();
    assert!(!picker_open(&view) && search(&view) == "mass", "the first Esc closes the picker alone");
    assert_eq!(view.focus, stop(ConverterTarget::Unit(Side::To)), "the focus is back on its button");
    assert_eq!(press(&mut view, StartKey::Escape, PLAIN), SettingsAction::None);
    assert_eq!(search(&view), "", "the second empties the search");
    assert_eq!(press(&mut view, StartKey::Escape, PLAIN), SettingsAction::Caption(CaptionCommand::Close), "the third closes the window");
}

#[test]
fn letters_jump_the_highlight_the_chip_shows_them_and_clears_when_their_time_is_up() {
    let mut view = window("en", BarStyle::Premium);
    view.focus = stop(ConverterTarget::Unit(Side::From));
    press(&mut view, StartKey::Enter, PLAIN);
    let now = Instant::now();
    assert_eq!(view.on_key(StartKeyEvent::Character(' '), now).action, SettingsAction::None, "a space before any letter does nothing");
    let typed = view.on_key(StartKeyEvent::Character('f'), now);
    assert_eq!(typed.action, SettingsAction::Converter(ConverterAction::JumpTyped), "the application is asked to keep time");
    view.on_key(StartKeyEvent::Character('t'), now);
    let chip = |view: &SettingsView, at: Instant| view.converter.as_ref().and_then(|state| state.jump_text(at).map(str::to_owned));
    assert_eq!(chip(&view, now), Some("ft".to_owned()));
    assert_eq!(view.converter_jump_clock(now + Duration::from_millis(1000)), Some(true));
    assert_eq!(view.converter_jump_clock(now + Duration::from_millis(1400)), Some(false), "1.4 s on, the letters go");
    assert_eq!(chip(&view, now + Duration::from_millis(1400)), None);
    assert!(picker_open(&view), "the sheet stays");
    press(&mut view, StartKey::Enter, PLAIN);
    assert_eq!(unit_of(&view, Side::From), unit("ft"), "Enter takes the unit the letters led to");
}

#[test]
fn the_wheel_scrolls_the_open_sheet_and_does_nothing_with_it_shut() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 360.0);
    draw_at(&device, &mut view, 100);
    let over_sheet = LogicalPoint { x: 400.0, y: 200.0 };
    pointer(&mut view, StartPointerEvent::Moved { position: over_sheet });
    assert!(!pointer(&mut view, StartPointerEvent::Wheel { delta: -120, control: false }), "no picker: nothing moves");
    open_picker(&device, &mut view, Side::From, 100);
    let before = picker_lines(&view);
    let probe = before[before.len() / 2].1;
    assert!(pointer(&mut view, StartPointerEvent::Wheel { delta: -120, control: false }), "open, a notch down scrolls");
    draw_at(&device, &mut view, 100);
    let top = |view: &SettingsView| picker_lines(view).into_iter().find(|(_, unit)| *unit == probe).map(|(bounds, _)| bounds.top);
    let (was, now) = (before.iter().find(|(_, unit)| *unit == probe).map(|(bounds, _)| bounds.top), top(&view));
    assert!(now < was, "the line moved up: {was:?} then {now:?}");
    assert!(pointer(&mut view, StartPointerEvent::Wheel { delta: 120, control: false }), "and a notch up scrolls back");
}

#[test]
fn a_press_off_the_sheet_closes_it_and_a_press_on_it_does_not() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 400.0);
    draw_at(&device, &mut view, 100);
    open_picker(&device, &mut view, Side::From, 100);
    let sheet = bounds_of(&view, ConverterTarget::PickerSheet);
    click(&mut view, LogicalPoint { x: sheet.left + 1.0, y: sheet.top + 1.0 });
    assert!(picker_open(&view), "a press on the sheet's own edge keeps it");
    assert_eq!(view.focus, stop(ConverterTarget::Unit(Side::From)));
    click(&mut view, LogicalPoint { x: 200.0, y: 250.0 });
    assert!(!picker_open(&view), "a press on bare page closes it");
    open_picker(&device, &mut view, Side::From, 100);
    let field = bounds_of(&view, ConverterTarget::Field(Side::From));
    click(&mut view, LogicalPoint { x: field.left + 4.0, y: centre(field).y });
    assert!(!picker_open(&view) && view.focus == Some(FROM_FIELD), "a press on a field closes it and takes the field");
    open_picker(&device, &mut view, Side::To, 100);
    press(&mut view, StartKey::Down, CONTROL);
    assert!(!picker_open(&view), "a new kind closes it");
    open_picker(&device, &mut view, Side::To, 100);
    press(&mut view, StartKey::Tab, PLAIN);
    assert!(!picker_open(&view), "Tab moves on and closes it");
}

#[test]
fn swap_carries_a_tip_with_its_keys_in_the_pointer_s_rest_and_the_keyboard_s_focus() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let mut view = sized(tag, BarStyle::Premium, 400.0);
        draw_at(&device, &mut view, 100);
        let swap = bounds_of(&view, ConverterTarget::Swap);
        assert!(view.converter_tip().is_none(), "{tag}: nothing under the pointer");
        pointer(&mut view, StartPointerEvent::Moved { position: centre(swap) });
        let tip = view.converter_tip().expect("Swap's tip");
        let keys: Vec<&str> = tip.chord.iter().map(|part| part.text.as_str()).collect();
        let (word, shift) = if tag == "en" { ("Swap", "Shift") } else { ("Inverser", "Maj") };
        assert_eq!((tip.owner, tip.words, keys, tip.anchor), (ConverterTipOwner::Swap, vec![word.to_owned()], vec!["Ctrl", shift, "S"], swap), "{tag}");
        view.hover = None;
        view.focus = stop(ConverterTarget::Swap);
        view.focus_visible = false;
        assert!(view.converter_tip().is_none(), "{tag}: a click's focus shows no tip");
        view.focus_visible = true;
        assert_eq!(view.converter_tip().map(|tip| tip.owner), Some(ConverterTipOwner::Swap), "{tag}: the keyboard's focus does");
    }
}

#[test]
fn a_unit_line_carries_the_tip_of_its_unit_with_a_line_for_each_flag_and_a_plain_unit_none() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        // A unit with a tip alone, one historical, one approximate, one plain.
        for (typed, id, lines) in [("smoot", "smoot", 1), ("cubit", "cubit", 2), ("planck", "planck_length", 2), ("km", "km", 0)] {
            let mut view = sized(tag, BarStyle::Premium, 400.0);
            draw_at(&device, &mut view, 100);
            open_picker(&device, &mut view, Side::From, 100);
            type_text(&mut view, typed);
            draw_at(&device, &mut view, 100);
            let wanted = unit(id);
            let found = picker_lines(&view).into_iter().find(|(_, listed)| *listed == wanted);
            let (bounds, _) = found.unwrap_or_else(|| panic!("{tag}: {id} is not in view"));
            pointer(&mut view, StartPointerEvent::Moved { position: centre(bounds) });
            let tip = view.converter_tip();
            assert_eq!(tip.as_ref().map_or(0, |tip| tip.words.len()), lines, "{tag}: {id}");
            if let Some(tip) = tip {
                assert_eq!(tip.words[0], catalog.text(wanted.tip().expect("a tip")), "{tag}: {id} says its own words first");
                assert!(matches!(tip.owner, ConverterTipOwner::Unit(_)) && tip.chord.is_empty() && tip.anchor == bounds, "{tag}: {id}");
            }
        }
    }
}

#[test]
fn a_press_held_in_the_window_is_reported_so_the_tip_goes() {
    let mut view = window("en", BarStyle::Premium);
    assert!(!view.converter_pressed());
    view.pressed = stop(ConverterTarget::Swap);
    assert!(view.converter_pressed());
}


