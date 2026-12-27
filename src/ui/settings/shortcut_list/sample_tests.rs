//! The Keyboard page's lines as a fixture: every group, every state, the
//! fixed keys of every table, so the pages laid out in every language and
//! width carry the whole list.

// -- Crate Imports --
use super::line::{Holder, LineSource, LineState, ListGroup, ShortcutLine, WinKey};
use crate::config::{HotkeyChord, HotkeyKey, HotkeySetting};
use crate::shortcuts::{SURFACE_KEYS, Scope, ShortcutDef, Surface, TOOL_KEYS, ToolScope};
use crate::ui::settings::outcome::HotkeyTarget;

pub(in crate::ui) fn chord(letter: u8) -> HotkeyChord {
    HotkeyChord { control: true, alt: false, shift: true, key: HotkeyKey::Letter(letter) }
}

fn hotkey(group: ListGroup, target: HotkeyTarget, name: Option<&str>, letter: Option<u8>, state: LineState) -> ShortcutLine {
    let hotkey = letter.map_or(HotkeySetting::Off, |letter| HotkeySetting::Chord(chord(letter)));
    ShortcutLine { group, source: LineSource::Hotkey { target, name: name.map(str::to_owned), hotkey }, state }
}

fn holder(target: HotkeyTarget, name: Option<&str>) -> Holder {
    Holder { target, name: name.map(str::to_owned) }
}

fn groups_of(def: &ShortcutDef) -> Vec<ListGroup> {
    match def.scope {
        Scope::Tool(ToolScope::Span) => vec![ListGroup::Hexspan],
        Scope::Tool(ToolScope::Pick) => vec![ListGroup::Hexpick],
        Scope::Tool(ToolScope::Both) => vec![ListGroup::Hexspan, ListGroup::Hexpick],
        Scope::Tool(ToolScope::Snap) => vec![ListGroup::Hexsnap],
        Scope::Surface(Surface::Start) => vec![ListGroup::Start],
        Scope::Surface(Surface::Converter) => vec![ListGroup::Converter],
        Scope::Surface(_) => vec![ListGroup::Windows],
        Scope::Global => Vec::new(),
    }
}

/// A hive with a name as long as one may be, which the model of these tests
/// holds with its shortcut.
pub(in crate::ui) const LONG_HIVE: &str = "Evening shift of the whole design team";

/// A line in each state, and every fixed key. Ctrl+Shift+K is asked for by
/// Hexspan's measure and a routine; Ctrl+C is Quiet mode's, shadowing
/// Hexspan's copy.
pub(in crate::ui) fn sample_lines() -> Vec<ShortcutLine> {
    let measure = holder(HotkeyTarget::Measure, None);
    let music = holder(HotkeyTarget::Routine("music".to_owned()), Some("Music"));
    let mut lines = vec![
        hotkey(ListGroup::Start, HotkeyTarget::Start, None, Some(b'S'), LineState::Working),
        hotkey(ListGroup::Hives, HotkeyTarget::PutBack, None, None, LineState::Working),
        hotkey(ListGroup::Hexway, HotkeyTarget::Quiet, None, Some(b'C'), LineState::TakenByApp(chord(b'C'))),
        hotkey(ListGroup::Hexway, HotkeyTarget::Tray, None, Some(b'T'), LineState::WaitsForTray(chord(b'T'))),
        hotkey(ListGroup::Hexspan, HotkeyTarget::Measure, None, Some(b'K'), LineState::ClashKept(music)),
        hotkey(ListGroup::Hexpick, HotkeyTarget::Pick, None, Some(b'P'), LineState::Working),
        hotkey(ListGroup::Hexboard, HotkeyTarget::Clipboard, None, None, LineState::Working),
        hotkey(ListGroup::Routines, HotkeyTarget::Routine("work".to_owned()), Some("Work"), Some(b'W'), LineState::Working),
        hotkey(
            ListGroup::Routines,
            HotkeyTarget::Routine("music".to_owned()),
            Some("Music"),
            Some(b'K'),
            LineState::ClashLost { other: measure, chord: chord(b'K') },
        ),
        hotkey(ListGroup::Routines, HotkeyTarget::Routine("morning".to_owned()), Some("Morning"), Some(b'M'), LineState::Working),
        hotkey(
            ListGroup::Routines,
            HotkeyTarget::Routine("close".to_owned()),
            Some("Close the day"),
            Some(b'D'),
            LineState::WaitsToRun(chord(b'D')),
        ),
        hotkey(
            ListGroup::Routines,
            HotkeyTarget::Routine("share".to_owned()),
            Some("Share screen setup"),
            Some(b'H'),
            LineState::Refused { chord: chord(b'H'), reason: "error 1409".to_owned() },
        ),
        hotkey(ListGroup::Routines, HotkeyTarget::Routine("later".to_owned()), Some("Later"), Some(b'L'), LineState::Pending(chord(b'L'))),
    ];
    let hive = ShortcutLine {
        group: ListGroup::Hives,
        source: LineSource::Hotkey {
            target: HotkeyTarget::Hive("evening".to_owned()),
            name: Some(LONG_HIVE.to_owned()),
            hotkey: HotkeySetting::Off,
        },
        state: LineState::Working,
    };
    lines.insert(2, hive);
    for (win, state) in [
        (WinKey::Tap, LineState::Working),
        (WinKey::Number, LineState::WaitsForWindows),
        (WinKey::Tray, LineState::WaitsForWindows),
        (WinKey::Taskbar, LineState::Working),
        (WinKey::QuickLink, LineState::Working),
    ] {
        lines.push(ShortcutLine { group: ListGroup::Hexway, source: LineSource::Win(win), state });
    }
    let clipboard = LineSource::Win(WinKey::ClipboardHistory);
    lines.push(ShortcutLine { group: ListGroup::Hexboard, source: clipboard, state: LineState::WaitsForWindows });
    for def in TOOL_KEYS.iter().chain(SURFACE_KEYS.iter()) {
        let shadowed = def.id == "span.copy";
        let state = if shadowed {
            let ctrl_c = HotkeyChord { shift: false, ..chord(b'C') };
            LineState::Shadowed { by: holder(HotkeyTarget::Quiet, None), chord: ctrl_c }
        } else {
            LineState::Working
        };
        for group in groups_of(def) {
            lines.push(ShortcutLine { group, source: LineSource::Table(def.id), state: state.clone() });
        }
    }
    lines
}
