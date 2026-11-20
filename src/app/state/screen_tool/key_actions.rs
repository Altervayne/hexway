//! What a key means to an open screen tool, apart from doing it: the one
//! place the overlays' keys are matched. Esc, the arrows (a pixel, ten with
//! Shift) and the zoom keys mean the same in both of Hexpick's tools; Enter
//! or Ctrl+C copy, Tab and the top row's first three keys change the mode,
//! and S and L toggle snapping and the loupe in Hexspan; Enter or Space pick
//! and R freezes again in Hexpick. Hexsnap's overlay has its own keys: Esc,
//! the arrows and the zoom keys as the others, Enter takes, Space drops a
//! corner, Tab and Shift+Tab and the top row's first five keys change the
//! mode, V the kind, S the snapping, Page Up and Page Down the level, and L
//! the loupe.

// -- Crate Imports --
use super::active_tool::ToolKind;
use crate::platform::{Key, KeyEvent, KeyModifiers};
use crate::screen_tools::Mode;

/// What a key asks of Hexsnap's overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SnapKey {
    Cancel,
    /// Take what is lit or drawn.
    Take,
    Nudge(Key, KeyModifiers),
    NextMode,
    PreviousMode,
    /// The mode at this place on the bar, from 1.
    Mode(u8),
    /// Photo or Video.
    Kind,
    /// The magnet: snapping off, or on again, and remembered.
    Snapping,
    /// A level in, or out.
    Level { inward: bool },
    /// Drop a corner at the pointer.
    Anchor,
    Loupe,
    ZoomIn,
    ZoomOut,
}

/// What a key asks of a tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyAction {
    Cancel,
    /// An arrow: the pointer moves, ten pixels when Shift is held.
    Nudge(Key, KeyModifiers),
    ZoomIn,
    ZoomOut,
    Copy,
    NextMode,
    /// A mode, by the top row's key for its place.
    Mode(Mode),
    Snap,
    Loupe,
    Pick,
    Refresh,
    /// One of Hexsnap's keys.
    Capture(SnapKey),
}

/// What `event` asks of the tool of `kind`; `None` when the tool ignores it.
pub(super) fn key_action(event: KeyEvent, kind: ToolKind) -> Option<KeyAction> {
    if kind == ToolKind::Snap {
        return snap_action(event).map(KeyAction::Capture);
    }
    match event {
        KeyEvent::Pressed { key: Key::Escape, .. } => Some(KeyAction::Cancel),
        KeyEvent::Pressed { key, modifiers, .. } if is_arrow(key) => Some(KeyAction::Nudge(key, modifiers)),
        KeyEvent::Character('+' | '=') => Some(KeyAction::ZoomIn),
        KeyEvent::Character('-') => Some(KeyAction::ZoomOut),
        other => match kind {
            ToolKind::Span => span_action(other),
            ToolKind::Pick => pick_action(other),
            ToolKind::Snap => None,
        },
    }
}

fn snap_action(event: KeyEvent) -> Option<SnapKey> {
    let key = match event {
        KeyEvent::Pressed { key: Key::Escape, .. } => SnapKey::Cancel,
        // A held key repeats: only the press itself takes or holds.
        KeyEvent::Pressed { key: Key::Enter, repeat: false, .. } => SnapKey::Take,
        KeyEvent::Pressed { key, modifiers, .. } if is_arrow(key) => SnapKey::Nudge(key, modifiers),
        KeyEvent::Pressed { key: Key::Tab, modifiers, .. } if modifiers.shift => SnapKey::PreviousMode,
        KeyEvent::Pressed { key: Key::Tab, .. } => SnapKey::NextMode,
        // The top row's keys by their place, whatever the layout types.
        KeyEvent::Pressed { key: Key::Digit(place @ 1..=5), .. } => SnapKey::Mode(place),
        KeyEvent::Pressed { key: Key::PageDown, .. } => SnapKey::Level { inward: true },
        KeyEvent::Pressed { key: Key::PageUp, .. } => SnapKey::Level { inward: false },
        KeyEvent::Character(' ') => SnapKey::Anchor,
        KeyEvent::Character('v' | 'V') => SnapKey::Kind,
        KeyEvent::Character('s' | 'S') => SnapKey::Snapping,
        KeyEvent::Character('l' | 'L') => SnapKey::Loupe,
        KeyEvent::Character('+' | '=') => SnapKey::ZoomIn,
        KeyEvent::Character('-') => SnapKey::ZoomOut,
        _ => return None,
    };
    Some(key)
}

fn span_action(event: KeyEvent) -> Option<KeyAction> {
    match event {
        KeyEvent::Pressed { key: Key::Enter, .. } => Some(KeyAction::Copy),
        KeyEvent::Pressed { key: Key::Letter('C'), modifiers: KeyModifiers { control: true, .. }, .. } => {
            Some(KeyAction::Copy)
        }
        KeyEvent::Pressed { key: Key::Tab, .. } => Some(KeyAction::NextMode),
        // The top row's keys by their place, whatever the layout types.
        KeyEvent::Pressed { key: Key::Digit(digit @ 1..=3), .. } => {
            Some(KeyAction::Mode(Mode::ALL[usize::from(digit - 1)]))
        }
        KeyEvent::Character('s' | 'S') => Some(KeyAction::Snap),
        KeyEvent::Character('l' | 'L') => Some(KeyAction::Loupe),
        _ => None,
    }
}

fn pick_action(event: KeyEvent) -> Option<KeyAction> {
    match event {
        KeyEvent::Pressed { key: Key::Enter, .. } | KeyEvent::Character(' ') => Some(KeyAction::Pick),
        KeyEvent::Character('r' | 'R') => Some(KeyAction::Refresh),
        _ => None,
    }
}

/// Whether `key` is one of the four arrows.
fn is_arrow(key: Key) -> bool {
    matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{KeyAction, SnapKey, key_action};
    use crate::app::state::screen_tool::active_tool::ToolKind;
    use crate::platform::{Key, KeyEvent, KeyModifiers};
    use crate::screen_tools::Mode;
    use crate::shortcuts::{Combo, KeyRef, Scope, TOOL_KEYS, ToolScope, key_by_id};

    impl SnapKey {
        fn id(self) -> &'static str {
            match self {
                SnapKey::Cancel => "snap.cancel",
                SnapKey::Take => "snap.capture",
                SnapKey::Nudge(_, modifiers) if modifiers.shift => "snap.move_far",
                SnapKey::Nudge(..) => "snap.move",
                SnapKey::NextMode => "snap.next_mode",
                SnapKey::PreviousMode => "snap.previous_mode",
                SnapKey::Mode(_) => "snap.mode",
                SnapKey::Kind => "snap.kind",
                SnapKey::Snapping => "snap.snap",
                SnapKey::Level { .. } => "snap.level",
                SnapKey::Anchor => "snap.anchor",
                SnapKey::Loupe => "snap.loupe",
                SnapKey::ZoomIn | SnapKey::ZoomOut => "snap.zoom",
            }
        }
    }

    impl KeyAction {
        /// The table entry this action answers.
        fn id(self) -> &'static str {
            match self {
                KeyAction::Capture(key) => key.id(),
                KeyAction::Cancel => "tool.cancel",
                KeyAction::Nudge(_, modifiers) if modifiers.shift => "tool.move_far",
                KeyAction::Nudge(..) => "tool.move",
                KeyAction::ZoomIn | KeyAction::ZoomOut => "tool.zoom",
                KeyAction::Copy => "span.copy",
                KeyAction::NextMode => "span.next_mode",
                KeyAction::Mode(Mode::Spacing) => "span.spacing",
                KeyAction::Mode(Mode::Line) => "span.line",
                KeyAction::Mode(Mode::Box) => "span.box",
                KeyAction::Snap => "span.snap",
                KeyAction::Loupe => "span.loupe",
                KeyAction::Pick => "pick.pick",
                KeyAction::Refresh => "pick.refresh",
            }
        }
    }

    /// The events a press of `combo` makes: several for a key with more than
    /// one spelling.
    fn events_of(combo: &Combo) -> Vec<KeyEvent> {
        let modifiers = KeyModifiers { shift: combo.mods.shift, control: combo.mods.control, alt: combo.mods.alt };
        let pressed = |key| KeyEvent::Pressed { key, modifiers, repeat: false };
        match combo.key {
            KeyRef::Escape => vec![pressed(Key::Escape)],
            KeyRef::Enter => vec![pressed(Key::Enter)],
            KeyRef::Tab => vec![pressed(Key::Tab)],
            KeyRef::Space => vec![KeyEvent::Character(' ')],
            KeyRef::Arrows => {
                [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown].into_iter().map(pressed).collect()
            }
            KeyRef::Plus => vec![KeyEvent::Character('+'), KeyEvent::Character('=')],
            KeyRef::Minus => vec![KeyEvent::Character('-')],
            KeyRef::Letter(code) if modifiers.control => vec![pressed(Key::Letter(char::from(code)))],
            KeyRef::Letter(code) => {
                let letter = char::from(code);
                vec![KeyEvent::Character(letter), KeyEvent::Character(letter.to_ascii_lowercase())]
            }
            KeyRef::Digit(place) if combo.by_place => vec![pressed(Key::Digit(place))],
            KeyRef::PageUp => vec![pressed(Key::PageUp)],
            KeyRef::PageDown => vec![pressed(Key::PageDown)],
            // Held, and read with the pointer by the drag it changes: no key
            // event comes for it (`snap_tool_tests` drives it).
            KeyRef::Control => Vec::new(),
            other => panic!("no event for {other:?}: add how a press of it reads"),
        }
    }

    fn kinds_of(scope: ToolScope) -> Vec<ToolKind> {
        match scope {
            ToolScope::Span => vec![ToolKind::Span],
            ToolScope::Pick => vec![ToolKind::Pick],
            ToolScope::Both => vec![ToolKind::Span, ToolKind::Pick],
            ToolScope::Snap => vec![ToolKind::Snap],
        }
    }

    #[test]
    fn every_key_the_tables_list_for_a_tool_asks_for_what_the_table_says_in_every_tool_that_hears_it() {
        for def in &TOOL_KEYS {
            let Scope::Tool(scope) = def.scope else {
                panic!("{} is not a tool key", def.id);
            };
            for combo in def.keys {
                for event in events_of(combo) {
                    for kind in kinds_of(scope) {
                        let action = key_action(event, kind)
                            .unwrap_or_else(|| panic!("{} {event:?} {kind:?}: ignored", def.id));
                        assert_eq!(action.id(), def.id, "{event:?} in {kind:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_action_a_key_can_ask_for_has_a_table_entry_that_its_tool_has() {
        let held = |shift, control| KeyModifiers { shift, control, alt: false };
        let mut keys = vec![Key::Escape, Key::Enter, Key::Tab, Key::ArrowUp, Key::Letter('C'), Key::PageUp, Key::PageDown];
        keys.extend((0..=9).map(Key::Digit));
        let mut sweep: Vec<KeyEvent> = (0..=u8::MAX).map(|code| KeyEvent::Character(char::from(code))).collect();
        for key in keys {
            for modifiers in [held(false, false), held(true, false), held(false, true)] {
                sweep.push(KeyEvent::Pressed { key, modifiers, repeat: false });
            }
        }
        for kind in [ToolKind::Span, ToolKind::Pick, ToolKind::Snap] {
            for event in &sweep {
                let Some(action) = key_action(*event, kind) else {
                    continue;
                };
                let def = key_by_id(action.id()).unwrap_or_else(|| panic!("{} has no table entry", action.id()));
                let Scope::Tool(scope) = def.scope else {
                    panic!("{} is not a tool key", def.id);
                };
                assert!(kinds_of(scope).contains(&kind), "{kind:?} answers {}, which its table does not give it", def.id);
            }
        }
        assert_eq!(key_action(KeyEvent::Character('r'), ToolKind::Span), None);
        assert_eq!(key_action(KeyEvent::Character('s'), ToolKind::Pick), None);
        assert_eq!(key_action(KeyEvent::Character('v'), ToolKind::Span), None, "V is Hexsnap's alone");
        assert_eq!(key_action(KeyEvent::Character('s'), ToolKind::Span), Some(KeyAction::Snap));
        assert_eq!(key_action(KeyEvent::Character('S'), ToolKind::Snap), Some(KeyAction::Capture(SnapKey::Snapping)), "Hexsnap's magnet");
        let alone = KeyEvent::Pressed { key: Key::Control, modifiers: KeyModifiers { control: true, ..KeyModifiers::default() }, repeat: false };
        for kind in [ToolKind::Span, ToolKind::Pick, ToolKind::Snap] {
            assert_eq!(key_action(alone, kind), None, "{kind:?}: Ctrl alone redraws the bar and asks the tool nothing");
        }
    }

    #[test]
    fn hexsnaps_keys_ask_for_their_own_meanings() {
        let pressed = |key, shift| KeyEvent::Pressed { key, modifiers: KeyModifiers { shift, ..KeyModifiers::default() }, repeat: false };
        let snap = |event| key_action(event, ToolKind::Snap);
        assert_eq!(snap(pressed(Key::Tab, true)), Some(KeyAction::Capture(SnapKey::PreviousMode)));
        assert_eq!(snap(pressed(Key::Digit(4), false)), Some(KeyAction::Capture(SnapKey::Mode(4))));
        assert_eq!(snap(pressed(Key::Digit(6), false)), None, "five modes at most");
        assert_eq!(snap(pressed(Key::PageDown, false)), Some(KeyAction::Capture(SnapKey::Level { inward: true })));
        assert_eq!(snap(pressed(Key::PageUp, false)), Some(KeyAction::Capture(SnapKey::Level { inward: false })));
        assert_eq!(snap(KeyEvent::Character(' ')), Some(KeyAction::Capture(SnapKey::Anchor)));
        assert_eq!(snap(pressed(Key::Escape, false)), Some(KeyAction::Capture(SnapKey::Cancel)));
        assert_eq!(snap(pressed(Key::Enter, false)), Some(KeyAction::Capture(SnapKey::Take)));
        let repeated = KeyEvent::Pressed { key: Key::Enter, modifiers: KeyModifiers::default(), repeat: true };
        assert_eq!(snap(repeated), None, "a held Enter holds then takes nothing more");
        assert_eq!(key_action(pressed(Key::PageDown, false), ToolKind::Span), None, "Hexspan steps no level");
    }
}
