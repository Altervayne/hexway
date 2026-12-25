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
        // A held Space is told from a new one by the fresh typing heard ahead of it.
        if matches!(event, KeyEvent::Pressed { key: Key::Typing, .. }) {
            if let Some(instance) = self.settings_app.pane_of(window).and_then(|pane| self.settings_app.pane_mut(pane)) {
                instance.view.typed_fresh();
            }
        }
        // Shift on its own and a fresh typing are heard for the Hexsnap editor; no pane takes them.
        if matches!(event, KeyEvent::Pressed { key: Key::Shift | Key::Typing, .. } | KeyEvent::Released { key: Key::Shift }) {
            return;
        }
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
                // A chord of a key the window has no command for may be the
                // one the Keyboard page's search field is asked to find.
                None => {
                    if let Some(chord) = field_chord(other) {
                        self.with_settings_view(|view| view.field_chord(chord));
                    }
                    return;
                }
            },
        };
        self.with_settings_view(|view| view.on_key(event, now));
    }
}

/// A letter or digit pressed with Ctrl or Alt, as a chord event.
fn field_chord(event: KeyEvent) -> Option<ChordKeyEvent> {
    let KeyEvent::Pressed { key, modifiers, repeat: false } = event else {
        return None;
    };
    if !(modifiers.control || modifiers.alt) {
        return None;
    }
    let key = match key {
        Key::Letter(code) => ChordKey::Letter(u8::try_from(code).ok()?),
        Key::Digit(number @ 0..=9) => ChordKey::Digit(b'0' + number),
        _ => return None,
    };
    Some(ChordKeyEvent {
        key,
        control: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        windows: false,
        released: false,
    })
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
        RawKey::Backspace => ChordKey::Backspace,
        RawKey::Up => ChordKey::Up,
        RawKey::Down => ChordKey::Down,
        RawKey::Left => ChordKey::Left,
        RawKey::Right => ChordKey::Right,
        RawKey::Plus => ChordKey::Plus,
        RawKey::Minus => ChordKey::Minus,
        RawKey::PrintScreen => ChordKey::PrintScreen,
        RawKey::Other => ChordKey::Other,
    }
}
