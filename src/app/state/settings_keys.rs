//! The settings window's keys: platform keys in the vocabulary Start and the
//! window share, a recorded shortcut's raw keys, and Back and Forward from a
//! mouse's side buttons or the keyboard's Browser keys.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::start_input::{key_modifiers, start_key};
use crate::platform::{Key, KeyEvent, KeyModifiers, RawKey};
use crate::ui::{ChordKey, ChordKeyEvent, StartKeyEvent};

impl AppState {
    /// A key reached the settings window.
    pub(super) fn on_settings_key(&mut self, event: KeyEvent) {
        let now = Instant::now();
        if let KeyEvent::Captured(captured) = event {
            let chord_key = ChordKeyEvent {
                key: chord_key(captured.key),
                control: captured.modifiers.control,
                alt: captured.modifiers.alt,
                shift: captured.modifiers.shift,
                windows: captured.windows,
                released: captured.released,
            };
            self.with_settings_view(|view| view.on_chord_key(chord_key));
            return;
        }
        let event = match event {
            // A mouse's side buttons and the Browser keys go Back and Forward.
            KeyEvent::Pressed { key: Key::GoBack, .. } => {
                self.with_settings_view(|view| view.go_back());
                return;
            }
            KeyEvent::Pressed { key: Key::GoForward, .. } => {
                self.with_settings_view(|view| view.go_forward());
                return;
            }
            KeyEvent::Character(character) => StartKeyEvent::Character(character),
            KeyEvent::Pressed {
                key,
                modifiers,
                repeat,
            } => match start_key(key, modifiers) {
                Some(key) => StartKeyEvent::Pressed {
                    key,
                    modifiers: key_modifiers(modifiers),
                    repeat,
                },
                None => return,
            },
            KeyEvent::Released { key } => match start_key(key, KeyModifiers::default()) {
                Some(key) => StartKeyEvent::Released(key),
                None => return,
            },
            KeyEvent::Captured(_) => return,
        };
        self.with_settings_view(|view| view.on_key(event, now));
    }
}

/// A raw key as a recorded shortcut reads it.
fn chord_key(key: RawKey) -> ChordKey {
    match key {
        RawKey::Modifier => ChordKey::Modifier,
        RawKey::Letter(code) => ChordKey::Letter(code),
        RawKey::Digit(code) => ChordKey::Digit(code),
        RawKey::Function(number) => ChordKey::Function(number),
        RawKey::Space => ChordKey::Space,
        RawKey::Escape => ChordKey::Escape,
        RawKey::Tab => ChordKey::Tab,
        RawKey::Command => ChordKey::Command,
        RawKey::Other => ChordKey::Other,
    }
}
