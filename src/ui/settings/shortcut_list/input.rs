//! What the list's controls do: the filter, Clear, the words typed in the
//! field, and Find by keys, which listens for a chord through the same raw
//! key mode a shortcut is recorded in and only reads it: nothing is
//! recorded, refused or registered, and a lone modifier is waited out.

// -- Crate Imports --
use super::keys::{Chord, Key, chord_text};
use super::state::{Filter, Find, ListState};
use crate::ui::controls::TextEdit;
use crate::ui::settings::SettingsView;
use crate::ui::settings::capture::{Capture, ChordKey, ChordKeyEvent};
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;

impl SettingsView {
    /// Activate one of the list's controls; `None` for any other target.
    pub(in crate::ui) fn shortcut_list_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        let outcome = match target {
            Target::Segment(RowId::ShortcutFilter, index) => {
                self.model.shortcuts.view.filter = Filter::ALL.get(index).copied().unwrap_or_default();
                SettingsOutcome::redraw(true)
            }
            Target::Button(RowId::ShortcutClear) => {
                let listening = self.model.shortcuts.view.find == Find::Listening;
                self.model.shortcuts.view.query.clear();
                self.model.shortcuts.view.find = Find::Idle;
                self.field = self.field.take().filter(|field| field.row != Some(RowId::ShortcutSearch));
                self.stop_finding(listening)
            }
            Target::Button(RowId::ShortcutFind) if self.model.shortcuts.view.find == Find::Listening => {
                self.model.shortcuts.view.find = Find::Idle;
                self.stop_finding(true)
            }
            Target::Button(RowId::ShortcutFind) => {
                self.leave_field();
                self.capture = Some(Capture::new(RowId::ShortcutFind));
                self.note = None;
                self.swap = None;
                self.model.shortcuts.view.find = Find::Listening;
                self.model.shortcuts.view.unread = false;
                SettingsOutcome::action(SettingsAction::CaptureStarted)
            }
            _ => return None,
        };
        Some(outcome)
    }

    /// Find by keys cannot be listening once the recording is gone (Back, a
    /// page change, the window losing the focus).
    pub(in crate::ui) fn forget_finding_without_capture(&mut self) {
        if self.capture.is_none() {
            self.forget_finding();
        }
    }

    /// Find by keys stops listening, as another recording takes the keys.
    pub(in crate::ui) fn forget_finding(&mut self) {
        let view = &mut self.model.shortcuts.view;
        if view.find == Find::Listening {
            view.find = Find::Idle;
        }
        view.unread = false;
    }

    /// Stop listening for a chord when `listening`, ending the raw key mode.
    fn stop_finding(&mut self, listening: bool) -> SettingsOutcome {
        self.model.shortcuts.view.unread = false;
        if !listening {
            return SettingsOutcome::redraw(true);
        }
        self.capture = None;
        SettingsOutcome::action(SettingsAction::CaptureEnded)
    }

    /// The field lost the focus with `text` in it.
    pub(in crate::ui) fn apply_shortcut_search(&mut self, text: &str) -> Option<SettingsOutcome> {
        follow_typing(&mut self.model.shortcuts.view, RowId::ShortcutSearch, text);
        Some(SettingsOutcome::redraw(true))
    }

    /// A key while Find by keys listens: a chord with a key ends it with the
    /// chord, Esc alone ends it with none, a modifier alone is waited out.
    pub(in crate::ui) fn find_key(&mut self, event: ChordKeyEvent) -> SettingsOutcome {
        if event.released {
            return SettingsOutcome::unchanged();
        }
        let bare = !(event.control || event.alt || event.shift || event.windows);
        let key = match event.key {
            ChordKey::Escape if bare => {
                self.model.shortcuts.view.find = Find::Idle;
                return self.stop_finding(true);
            }
            ChordKey::Modifier => return SettingsOutcome::unchanged(),
            // A key it cannot name is said at once, and listening goes on.
            ChordKey::Other => {
                self.model.shortcuts.view.unread = true;
                return SettingsOutcome::redraw(true);
            }
            ChordKey::Escape => Key::Escape,
            ChordKey::Letter(code) => Key::Letter(code),
            ChordKey::Digit(code) => Key::Digit(code),
            ChordKey::Function(number) => Key::Function(number),
            ChordKey::Space => Key::Space,
            ChordKey::Tab => Key::Tab,
            ChordKey::Command => Key::Enter,
            ChordKey::Backspace => Key::Backspace,
            ChordKey::Up => Key::Up,
            ChordKey::Down => Key::Down,
            ChordKey::Left => Key::Left,
            ChordKey::Right => Key::Right,
            ChordKey::Plus => Key::Plus,
            ChordKey::Minus => Key::Minus,
            ChordKey::PrintScreen => Key::PrintScreen,
        };
        let chord =
            Chord { control: event.control, alt: event.alt, shift: event.shift, windows: event.windows, key: Some(key) };
        self.found_chord(chord)
    }

    /// A chord pressed while the search field has the focus, one of the keys
    /// the field's own editing does not take: it narrows the list as Find by
    /// keys does, and the field shows it.
    pub fn field_chord(&mut self, event: ChordKeyEvent) -> SettingsOutcome {
        if self.is_converter() {
            return self.converter_chord(event);
        }
        let editing = self.field.as_ref().is_some_and(|field| field.row == Some(RowId::ShortcutSearch));
        let key = match event.key {
            ChordKey::Letter(code) if editing && !event.released => Key::Letter(code),
            ChordKey::Digit(code) if editing && !event.released => Key::Digit(code),
            _ => return SettingsOutcome::unchanged(),
        };
        let chord =
            Chord { control: event.control, alt: event.alt, shift: event.shift, windows: event.windows, key: Some(key) };
        let words = chord_text(&chord, self.catalog);
        if let Some(field) = self.field.as_mut() {
            field.edit = TextEdit::with_text(&words);
        }
        self.caret_generation += 1;
        let view = &mut self.model.shortcuts.view;
        view.query = words;
        view.find = Find::Pressed(chord);
        self.scroll = 0.0;
        SettingsOutcome::redraw(true)
    }

    /// One of Hexway's own hotkeys was pressed while Find by keys listened.
    pub(in crate::ui) fn find_held(&mut self, chord: crate::config::HotkeyChord) -> SettingsOutcome {
        self.found_chord(Chord::of_hotkey(chord))
    }

    /// The list narrows to what uses `chord`.
    fn found_chord(&mut self, chord: Chord) -> SettingsOutcome {
        let words = chord_text(&chord, self.catalog);
        let view = &mut self.model.shortcuts.view;
        view.query = words;
        view.find = Find::Pressed(chord);
        self.scroll = 0.0;
        self.stop_finding(true)
    }
}

/// The field's words changed: they narrow the list, and a chord found
/// earlier no longer stands for them.
pub(in crate::ui) fn follow_typing(view: &mut ListState, row: RowId, text: &str) {
    if row == RowId::ShortcutSearch && view.query != text {
        view.query = text.to_owned();
        view.find = Find::Idle;
    }
}
