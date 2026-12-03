//! The converter window's Number bases page choices as the settings view
//! drives them: the mode and the width answering the pointer and the keyboard.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::converter_window_tests::{centre, converter_hits, draw, press, type_text, window};
use super::target::Target;
use super::SettingsView;
use crate::config::BarStyle;
use crate::render::RenderDevice;
use crate::ui::converter::ConverterTarget;
use crate::ui::start::{Prefill, StartButton, StartKey, StartModifiers, StartPointerEvent};

fn stop(target: ConverterTarget) -> Option<Target> {
    Some(Target::Converter(target))
}

fn texts(view: &SettingsView, rows: usize) -> Vec<String> {
    let state = view.converter.as_ref().expect("a converter");
    (0..rows).map(|at| state.row_code(at).unwrap_or_default()).collect()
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
