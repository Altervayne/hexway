//! The keys a Hexsnap editor acts on, read from the window's events: a typed
//! letter, which may name a tool; Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z for the
//! undo; Ctrl+A; Ctrl+Enter for Done; Enter; Tab and Shift+Tab; Delete and
//! Backspace; the arrows, with Shift for the long step; over a recording
//! Space, Home and End as well. A key held down repeats: the undo and the
//! arrows act on each repeat, nothing else does, so an Enter held from the
//! capture never presses a cell twice. A character typed fresh is announced
//! ahead of its key, so the view tells a press of Space or a letter from the
//! repeat of one held. While a text
//! box is open the keyboard is its own (`typing`). Ctrl+W closes the window;
//! the band asking before a close takes its own few keys, none on a repeat.

// Submodules.
mod typing;
#[cfg(test)]
mod video_tests;

pub(super) use typing::ClipboardAsks;

// -- Crate Imports --
use crate::platform::{Key, KeyEvent, KeyModifiers};
use crate::ui::{BandKey, EditorKey};

/// The editor key `event` stands for, if it is one.
pub(super) fn editor_key(event: &KeyEvent) -> Option<EditorKey> {
    match *event {
        KeyEvent::Character(' ') => Some(EditorKey::Space),
        KeyEvent::Character(letter) => letter.is_ascii_alphabetic().then_some(EditorKey::Letter(letter)),
        KeyEvent::Pressed { key, modifiers, repeat } => pressed(key, modifiers, repeat),
        KeyEvent::Released { key: Key::Space } => Some(EditorKey::SpaceUp),
        KeyEvent::Released { .. } | KeyEvent::Captured(_) => None,
    }
}

fn pressed(key: Key, modifiers: KeyModifiers, repeat: bool) -> Option<EditorKey> {
    let KeyModifiers { shift, control, alt } = modifiers;
    if alt {
        return None;
    }
    let nudge = |across, down| (!control).then_some(EditorKey::Nudge { across, down, big: shift, held: repeat });
    let command = match key {
        Key::Letter('Z') if control && shift => EditorKey::Redo,
        Key::Letter('Z') if control => EditorKey::Undo,
        Key::Letter('Y') if control => EditorKey::Redo,
        Key::Letter('A') if control => EditorKey::SelectAll,
        Key::Enter if control => EditorKey::Done,
        Key::Enter => EditorKey::Enter,
        Key::Tab if !control => EditorKey::Tab { back: shift },
        Key::Delete | Key::Backspace if !control => EditorKey::Delete,
        Key::Home if !control && !shift => EditorKey::Home,
        Key::End if !control && !shift => EditorKey::End,
        Key::Typing => EditorKey::Typing,
        Key::ArrowLeft => nudge(-1, 0)?,
        Key::ArrowRight => nudge(1, 0)?,
        Key::ArrowUp => nudge(0, -1)?,
        Key::ArrowDown => nudge(0, 1)?,
        _ => return None,
    };
    let repeats = matches!(command, EditorKey::Undo | EditorKey::Redo | EditorKey::Nudge { .. });
    (!repeat || repeats).then_some(command)
}

/// The key `event` stands for on the band asking before a close: Esc,
/// Enter, Tab and Shift+Tab, and the arrows. A repeat is none of them, so a
/// key held from the close never answers it.
pub(super) fn band_key(event: &KeyEvent) -> Option<BandKey> {
    let KeyEvent::Pressed { key, modifiers, repeat: false } = *event else {
        return None;
    };
    if modifiers.control || modifiers.alt {
        return None;
    }
    match key {
        Key::Escape => Some(BandKey::Cancel),
        Key::Enter => Some(BandKey::Answer),
        Key::Tab if modifiers.shift => Some(BandKey::Previous),
        Key::Tab | Key::ArrowRight | Key::ArrowDown => Some(BandKey::Next),
        Key::ArrowLeft | Key::ArrowUp => Some(BandKey::Previous),
        _ => None,
    }
}

/// Whether `event` is Ctrl+W, which closes the editor, held down once.
pub(super) fn closes_window(event: &KeyEvent) -> bool {
    matches!(*event, KeyEvent::Pressed { key: Key::Letter('W'), modifiers: KeyModifiers { control: true, alt: false, .. }, repeat: false })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{band_key, closes_window, editor_key};
    use crate::platform::{Key, KeyEvent, KeyModifiers};
    use crate::ui::{BandKey, EditorKey};

    const PLAIN: KeyModifiers = KeyModifiers { shift: false, control: false, alt: false };
    const CONTROL: KeyModifiers = KeyModifiers { control: true, ..PLAIN };
    const SHIFT: KeyModifiers = KeyModifiers { shift: true, ..PLAIN };

    fn press(key: Key, modifiers: KeyModifiers) -> Option<EditorKey> {
        editor_key(&KeyEvent::Pressed { key, modifiers, repeat: false })
    }

    #[test]
    fn the_undo_chords_and_ctrl_a_and_ctrl_enter_read_as_their_commands() {
        assert_eq!(press(Key::Letter('Z'), CONTROL), Some(EditorKey::Undo));
        assert_eq!(press(Key::Letter('Y'), CONTROL), Some(EditorKey::Redo));
        assert_eq!(press(Key::Letter('Z'), KeyModifiers { shift: true, ..CONTROL }), Some(EditorKey::Redo));
        assert_eq!(press(Key::Letter('A'), CONTROL), Some(EditorKey::SelectAll));
        assert_eq!(press(Key::Enter, CONTROL), Some(EditorKey::Done));
        assert_eq!(press(Key::Enter, PLAIN), Some(EditorKey::Enter));
        assert_eq!(press(Key::Letter('Q'), CONTROL), None);
        assert_eq!(press(Key::Letter('Z'), KeyModifiers { alt: true, ..CONTROL }), None, "AltGr is Ctrl and Alt: it types");
    }

    #[test]
    fn tab_goes_forward_and_with_shift_back_and_delete_and_backspace_delete() {
        assert_eq!(press(Key::Tab, PLAIN), Some(EditorKey::Tab { back: false }));
        assert_eq!(press(Key::Tab, SHIFT), Some(EditorKey::Tab { back: true }));
        assert_eq!(press(Key::Tab, CONTROL), None);
        assert_eq!(press(Key::Delete, PLAIN), Some(EditorKey::Delete));
        assert_eq!(press(Key::Backspace, PLAIN), Some(EditorKey::Delete));
    }

    #[test]
    fn an_arrow_nudges_by_one_and_with_shift_by_ten_and_with_ctrl_not_at_all() {
        assert_eq!(press(Key::ArrowLeft, PLAIN), Some(EditorKey::Nudge { across: -1, down: 0, big: false, held: false }));
        assert_eq!(press(Key::ArrowDown, SHIFT), Some(EditorKey::Nudge { across: 0, down: 1, big: true, held: false }));
        assert_eq!(press(Key::ArrowUp, PLAIN), Some(EditorKey::Nudge { across: 0, down: -1, big: false, held: false }));
        assert_eq!(press(Key::ArrowRight, CONTROL), None);
    }

    #[test]
    fn a_typed_letter_is_a_letter_and_nothing_else_typed_is_a_key() {
        assert_eq!(editor_key(&KeyEvent::Character('p')), Some(EditorKey::Letter('p')));
        assert_eq!(editor_key(&KeyEvent::Character('7')), None);
        assert_eq!(editor_key(&KeyEvent::Released { key: Key::Enter }), None);
    }

    #[test]
    fn space_home_and_end_and_the_fresh_character_signal_are_keys_and_home_with_ctrl_or_shift_is_not() {
        assert_eq!(editor_key(&KeyEvent::Character(' ')), Some(EditorKey::Space));
        assert_eq!(press(Key::Home, PLAIN), Some(EditorKey::Home));
        assert_eq!(press(Key::End, PLAIN), Some(EditorKey::End));
        assert_eq!((press(Key::Home, CONTROL), press(Key::End, SHIFT)), (None, None), "the table lists them bare");
        assert_eq!(press(Key::Typing, PLAIN), Some(EditorKey::Typing));
        let repeat = |key| editor_key(&KeyEvent::Pressed { key, modifiers: PLAIN, repeat: true });
        assert_eq!((repeat(Key::Home), repeat(Key::End)), (None, None), "a held Home does not repeat");
    }

    #[test]
    fn a_held_key_repeats_only_for_the_undo_and_the_arrows_and_never_for_enter() {
        let repeat = |key, modifiers| editor_key(&KeyEvent::Pressed { key, modifiers, repeat: true });
        assert_eq!(repeat(Key::Enter, PLAIN), None, "an Enter held from the capture");
        assert_eq!(repeat(Key::Enter, CONTROL), None);
        assert_eq!(repeat(Key::Delete, PLAIN), None);
        assert_eq!(repeat(Key::Tab, PLAIN), None);
        assert_eq!(repeat(Key::Letter('A'), CONTROL), None);
        assert_eq!(repeat(Key::Letter('Z'), CONTROL), Some(EditorKey::Undo));
        assert_eq!(repeat(Key::ArrowLeft, SHIFT), Some(EditorKey::Nudge { across: -1, down: 0, big: true, held: true }));
    }

    #[test]
    fn the_close_band_takes_esc_enter_tab_and_the_arrows_and_never_the_key_held_from_the_close() {
        let band = |key, modifiers| band_key(&KeyEvent::Pressed { key, modifiers, repeat: false });
        assert_eq!(band(Key::Escape, PLAIN), Some(BandKey::Cancel));
        assert_eq!(band(Key::Enter, PLAIN), Some(BandKey::Answer));
        assert_eq!(band(Key::Tab, PLAIN), Some(BandKey::Next));
        assert_eq!(band(Key::Tab, SHIFT), Some(BandKey::Previous));
        assert_eq!((band(Key::ArrowRight, PLAIN), band(Key::ArrowDown, PLAIN)), (Some(BandKey::Next), Some(BandKey::Next)));
        assert_eq!((band(Key::ArrowLeft, PLAIN), band(Key::ArrowUp, PLAIN)), (Some(BandKey::Previous), Some(BandKey::Previous)));
        assert_eq!(band(Key::Enter, CONTROL), None, "Ctrl+Enter is Done's, not the band's");
        assert_eq!(band(Key::Letter('W'), CONTROL), None, "a second Ctrl+W changes nothing");
        assert_eq!(band(Key::Letter('S'), PLAIN), None);
        for key in [Key::Enter, Key::Escape, Key::Tab] {
            assert_eq!(band_key(&KeyEvent::Pressed { key, modifiers: PLAIN, repeat: true }), None, "a repeat answers nothing");
        }
        assert_eq!(band_key(&KeyEvent::Released { key: Key::Enter }), None);
        assert!(closes_window(&KeyEvent::Pressed { key: Key::Letter('W'), modifiers: CONTROL, repeat: false }));
        assert!(!closes_window(&KeyEvent::Pressed { key: Key::Letter('W'), modifiers: CONTROL, repeat: true }), "held: one close");
        assert!(!closes_window(&KeyEvent::Pressed { key: Key::Letter('W'), modifiers: KeyModifiers { alt: true, ..CONTROL }, repeat: false }));
        assert!(!closes_window(&KeyEvent::Pressed { key: Key::Letter('W'), modifiers: PLAIN, repeat: false }));
    }
}
