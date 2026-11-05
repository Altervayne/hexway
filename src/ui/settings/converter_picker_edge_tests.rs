//! The converter window's picker and tips at their edges: a tip let go when
//! the window is not in front, the keyboard's Swap tip at once beside the
//! pointer's, a wheel notch reading again what the pointer rests on, and the
//! sheet's keys with Shift and Alt, Home, End and the pages.

// -- Crate Imports --
use super::converter_picker_tests::{PLAIN, bounds_of, draw_at, open_picker, picker_lines, picker_open, pointer, sized, stop, unit_of};
use super::converter_window_tests::{centre, press};
use crate::config::BarStyle;
use crate::render::RenderDevice;
use crate::ui::converter::{ConverterTarget, ConverterTipOwner, Side};
use crate::ui::start::converter_core::units_of;
use crate::ui::start::{StartKey, StartModifiers, StartPointerEvent};

#[test]
fn a_window_that_is_not_in_front_shows_no_tip() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 400.0);
    draw_at(&device, &mut view, 100);
    let swap = centre(bounds_of(&view, ConverterTarget::Swap));
    pointer(&mut view, StartPointerEvent::Moved { position: swap });
    assert!(view.converter_tip().is_some() && !view.converter_pressed());
    view.set_window_state(false, false);
    assert!(view.converter_tip().is_none() && view.converter_pressed(), "behind another window, no tip and the tip is let go");
    view.set_window_state(true, false);
    assert!(view.converter_tip().is_some());
}

#[test]
fn the_keyboard_s_swap_tip_is_at_once_the_pointer_s_waits_and_another_control_under_the_pointer_hides_neither() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 400.0);
    draw_at(&device, &mut view, 100);
    let (swap, copy) = (centre(bounds_of(&view, ConverterTarget::Swap)), centre(bounds_of(&view, ConverterTarget::Copy)));
    pointer(&mut view, StartPointerEvent::Moved { position: swap });
    assert_eq!(view.converter_tip().map(|tip| tip.immediate), Some(false), "the pointer's rest waits");
    view.hover = None;
    view.focus = stop(ConverterTarget::Swap);
    view.focus_visible = true;
    assert_eq!(view.converter_tip().map(|tip| tip.immediate), Some(true), "the keyboard's focus does not");
    pointer(&mut view, StartPointerEvent::Moved { position: copy });
    assert_eq!(view.hover, stop(ConverterTarget::Copy));
    let tip = view.converter_tip().expect("the focus still tells");
    assert!(tip.immediate && tip.owner == ConverterTipOwner::Swap, "a pointer on Copy does not suppress it");
}

#[test]
fn a_wheel_notch_reads_again_what_the_pointer_rests_on() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 360.0);
    open_picker(&device, &mut view, Side::From, 100);
    let rows = picker_lines(&view);
    let at = centre(rows[2].0);
    pointer(&mut view, StartPointerEvent::Moved { position: at });
    let before = view.hover;
    assert_eq!(before, stop(ConverterTarget::Picker(rows[2].1)));
    assert!(pointer(&mut view, StartPointerEvent::Wheel { delta: -120, control: false }));
    draw_at(&device, &mut view, 100);
    assert_eq!(view.hover, view.hit_at(at), "the pointer did not move, the list did");
    assert_ne!(view.hover, before, "and what it rests on changed with it");
}

#[test]
fn shift_and_alt_arrows_are_the_sheet_s_and_home_end_and_the_pages_move_its_highlight() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 400.0);
    open_picker(&device, &mut view, Side::From, 100);
    let shown = unit_of(&view, Side::From);
    let listed = units_of(shown.category());
    for modifiers in [StartModifiers { shift: true, ..PLAIN }, StartModifiers { alt: true, ..PLAIN }] {
        press(&mut view, StartKey::Down, modifiers);
        press(&mut view, StartKey::Up, modifiers);
        assert!(picker_open(&view) && unit_of(&view, Side::From) == shown, "{modifiers:?} stepped the unit under the sheet");
    }
    press(&mut view, StartKey::End, PLAIN);
    press(&mut view, StartKey::Enter, PLAIN);
    assert_eq!(unit_of(&view, Side::From), *listed.last().expect("units"), "End then Enter takes the last unit");
    open_picker(&device, &mut view, Side::From, 100);
    press(&mut view, StartKey::Home, PLAIN);
    press(&mut view, StartKey::Enter, PLAIN);
    assert_eq!(unit_of(&view, Side::From), listed[0], "Home then Enter takes the first");
    open_picker(&device, &mut view, Side::From, 100);
    press(&mut view, StartKey::PageDown, PLAIN);
    press(&mut view, StartKey::Enter, PLAIN);
    assert_eq!(unit_of(&view, Side::From), listed[12], "a page down is the sheet's twelve lines on from the first");
}
