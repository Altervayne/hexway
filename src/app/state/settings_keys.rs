//! The settings window's and the editor window's keys: platform keys in the
//! vocabulary Start and the windows share, a recorded shortcut's raw keys,
//! Back and Forward from a mouse's side buttons or the keyboard's Browser
//! keys, and the editor window's Ctrl+W and Ctrl+D.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::settings_window::Pane;
use crate::app::input_words::start_key_event;
use crate::platform::{Key, KeyEvent, RawKey, WindowHandle};
use crate::ui::{ChordKey, ChordKeyEvent};

impl AppState {
    /// A key reached the settings window or the editor window.
    pub(super) fn on_settings_key(&mut self, window: WindowHandle, event: KeyEvent) {
        let Some(pane) = self.settings_app.pane_of(window) else {
            return;
        };
        self.settings_app.acting = pane;
        let now = Instant::now();
        if pane == Pane::Record {
            // Ctrl+W closes the editor window from any focus, a field's text
            // applied first; Ctrl+D duplicates the step row focused.
            match event {
                KeyEvent::Pressed { key: Key::Letter('W'), modifiers, .. } if modifiers.control && !modifiers.alt => {
                    self.close_record_window();
                    return;
                }
                KeyEvent::Pressed { key: Key::Letter('D'), modifiers, .. } if modifiers.control && !modifiers.alt => {
                    self.with_settings_view(|view| view.step_row_command(true));
                    return;
                }
                _ => {}
            }
        }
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
            other => match start_key_event(other) {
                Some(event) => event,
                None => return,
            },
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
