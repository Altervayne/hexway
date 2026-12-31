//! Platform keys and pointer events in the vocabulary Start, the settings
//! window and the installer's window share: command keys by what they mean,
//! the modifiers held, and pointer events in a window's own DIPs.

// -- Crate Imports --
use crate::platform::{
    Key, KeyEvent, KeyModifiers, MouseButton, MouseEvent, PhysicalPoint, PointerKind, PointerModifiers,
};
use crate::render::LogicalPoint;
use crate::ui::{StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};

/// A platform command key in the shared vocabulary. Of the Ctrl+letter
/// chords, Ctrl+A, Ctrl+C, Ctrl+F, Ctrl+V, Ctrl+X, Ctrl+Z, Ctrl+Shift+Z and
/// Ctrl+Y mean something.
pub(in crate::app) fn start_key(key: Key, modifiers: KeyModifiers) -> Option<StartKey> {
    let key = match key {
        Key::Escape => StartKey::Escape,
        Key::Enter => StartKey::Enter,
        Key::ArrowUp => StartKey::Up,
        Key::ArrowDown => StartKey::Down,
        Key::ArrowLeft => StartKey::Left,
        Key::ArrowRight => StartKey::Right,
        Key::Home => StartKey::Home,
        Key::End => StartKey::End,
        Key::PageUp => StartKey::PageUp,
        Key::PageDown => StartKey::PageDown,
        Key::Tab => StartKey::Tab,
        Key::Backspace => StartKey::Backspace,
        Key::Delete => StartKey::Delete,
        Key::Insert => StartKey::Insert,
        Key::F2 => StartKey::Rename,
        Key::F3 => StartKey::Find,
        Key::F10 | Key::Apps => StartKey::ContextMenu,
        Key::Space => StartKey::Select,
        Key::Plus => StartKey::Bigger,
        Key::Minus => StartKey::Smaller,
        Key::Letter('A') => StartKey::SelectAll,
        Key::Letter('F') => StartKey::Find,
        Key::Letter('C') => StartKey::Copy,
        Key::Letter('V') => StartKey::Paste,
        Key::Letter('X') => StartKey::Cut,
        Key::Letter('Z') if modifiers.shift => StartKey::Redo,
        Key::Letter('Z') => StartKey::Undo,
        Key::Letter('Y') => StartKey::Redo,
        Key::Letter(_) | Key::Digit(_) | Key::ControlDigit(_) | Key::Control | Key::Shift | Key::Typing | Key::GoBack | Key::GoForward => return None,
    };
    Some(key)
}

pub(in crate::app) fn key_modifiers(modifiers: KeyModifiers) -> StartModifiers {
    StartModifiers {
        shift: modifiers.shift,
        control: modifiers.control,
        alt: modifiers.alt,
    }
}

pub(in crate::app) fn pointer_modifiers(modifiers: PointerModifiers) -> StartModifiers {
    StartModifiers {
        shift: modifiers.shift,
        control: modifiers.control,
        alt: modifiers.alt,
    }
}

/// A key event in the shared vocabulary; `None` for a key it has no word
/// for, or a raw chord being recorded.
pub(in crate::app) fn start_key_event(event: KeyEvent) -> Option<StartKeyEvent> {
    Some(match event {
        KeyEvent::Character(character) => StartKeyEvent::Character(character),
        KeyEvent::Pressed { key, modifiers, repeat } => StartKeyEvent::Pressed {
            key: start_key(key, modifiers)?,
            modifiers: key_modifiers(modifiers),
            repeat,
        },
        KeyEvent::Released { key } => StartKeyEvent::Released(start_key(key, KeyModifiers::default())?),
        KeyEvent::Captured(_) => return None,
    })
}

/// A pointer event in the shared vocabulary, its position turned into the
/// window's own DIPs by `local`.
pub(in crate::app) fn start_pointer_event(
    event: MouseEvent,
    local: impl Fn(PhysicalPoint) -> LogicalPoint,
) -> StartPointerEvent {
    let button = |button| match button {
        MouseButton::Left => StartButton::Primary,
        MouseButton::Middle => StartButton::Middle,
        MouseButton::Right => StartButton::Secondary,
    };
    match event {
        MouseEvent::Moved { position } => StartPointerEvent::Moved { position: local(position) },
        MouseEvent::Exited => StartPointerEvent::Exited,
        MouseEvent::Pressed { button: pressed, position, modifiers, kind, .. } => StartPointerEvent::Pressed {
            position: local(position),
            button: button(pressed),
            modifiers: pointer_modifiers(modifiers),
            touch: kind != PointerKind::Mouse,
        },
        MouseEvent::Released { button: released, position, modifiers } => StartPointerEvent::Released {
            position: local(position),
            button: button(released),
            modifiers: pointer_modifiers(modifiers),
        },
        MouseEvent::Wheel { delta, modifiers, .. } => StartPointerEvent::Wheel { delta, control: modifiers.control },
        MouseEvent::CaptureLost => StartPointerEvent::CaptureLost,
    }
}
