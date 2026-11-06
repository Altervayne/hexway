//! The converter's keys in the shortcut tables, pushed through the real
//! window: each key an entry lists is handled and does what the entry says,
//! in both languages' windows, and a Tools page leaves Swap alone.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::capture::{ChordKey, ChordKeyEvent};
use super::converter_window_tests::{field_text, window};
use super::outcome::{CaptionCommand, SettingsAction, SettingsOutcome};
use super::target::Target;
use super::{ConverterAction, SettingsView};
use crate::config::BarStyle;
use crate::render::theme::Rgb8;
use crate::shortcuts::{Combo, KeyRef, SURFACE_KEYS, Scope, ShortcutDef, Surface};
use crate::ui::converter::{ConverterTarget, Side};
use crate::ui::start::{Prefill, StartKey, StartKeyEvent, StartModifiers};

fn converter_entries() -> Vec<&'static ShortcutDef> {
    SURFACE_KEYS.iter().filter(|def| def.scope == Scope::Surface(Surface::Converter)).collect()
}

/// What the window does with one press of `combo`: one outcome for each way
/// the key can reach it (the arrows are two keys).
fn pressed(view: &mut SettingsView, combo: &Combo) -> Vec<SettingsOutcome> {
    let modifiers = StartModifiers { shift: combo.mods.shift, control: combo.mods.control, alt: combo.mods.alt };
    let mut key = |key| view.on_key(StartKeyEvent::Pressed { key, modifiers, repeat: false }, Instant::now());
    match combo.key {
        KeyRef::Escape => vec![key(StartKey::Escape)],
        KeyRef::Enter => vec![key(StartKey::Enter)],
        KeyRef::UpDown => vec![key(StartKey::Down), key(StartKey::Up)],
        KeyRef::Letter(b'F') if combo.mods.control => vec![key(StartKey::Find)],
        KeyRef::Letter(code) => {
            let chord = ChordKeyEvent {
                key: ChordKey::Letter(code),
                control: combo.mods.control,
                alt: combo.mods.alt,
                shift: combo.mods.shift,
                windows: false,
                released: false,
            };
            vec![view.field_chord(chord)]
        }
        other => panic!("no event for {other:?}: add how a press of it reaches the window"),
    }
}

fn kind_of(view: &SettingsView) -> crate::ui::start::converter_core::CategoryRef {
    view.converter.as_ref().expect("a converter").model.category()
}

#[test]
fn every_key_the_tables_list_for_the_converter_is_handled_and_does_what_its_entry_says() {
    assert_eq!(converter_entries().len(), 5, "close, copy, swap, category, search");
    for tag in ["en", "fr"] {
        for def in converter_entries() {
            for combo in def.keys {
                let mut view = window(tag, BarStyle::Premium);
                let (text, kind) = (field_text(&view, Side::From), kind_of(&view));
                let outcomes = pressed(&mut view, combo);
                assert!(outcomes.iter().all(|outcome| *outcome != SettingsOutcome::unchanged()), "{tag} {}: {combo:?} is ignored", def.id);
                let first = &outcomes[0];
                match def.id {
                    "converter.close" => assert_eq!(first.action, SettingsAction::Caption(CaptionCommand::Close)),
                    "converter.copy" => assert!(matches!(first.action, SettingsAction::Converter(ConverterAction::Copy(_)))),
                    "converter.swap" => assert_ne!(field_text(&view, Side::From), text, "{tag}: the units traded"),
                    "converter.category" => assert_eq!(kind_of(&view), kind, "{tag}: down then up comes back"),
                    "converter.search" => assert_eq!(view.focus, Some(Target::Converter(ConverterTarget::Search))),
                    other => panic!("{other} has no check: say what its key does"),
                }
            }
        }
    }
}

#[test]
fn a_tools_page_leaves_swap_alone_and_keeps_the_rest() {
    let mut view = window("en", BarStyle::Premium);
    assert!(view.converter_prefill(&Prefill::Colour { rgb: Rgb8::new(1, 2, 3), alpha: 255 }));
    let swap = SURFACE_KEYS.iter().find(|def| def.id == "converter.swap").expect("an entry");
    let outcomes = pressed(&mut view, &swap.keys[0]);
    assert_eq!(outcomes[0], SettingsOutcome::unchanged(), "nothing to swap on the Colour page");
    let close = SURFACE_KEYS.iter().find(|def| def.id == "converter.close").expect("an entry");
    assert_eq!(pressed(&mut view, &close.keys[0])[0].action, SettingsAction::Caption(CaptionCommand::Close));
}
