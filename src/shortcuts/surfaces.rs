//! The keys Hexway's own windows answer while they have the keyboard: a
//! curated few of the many a window hears, each one a handler in that window
//! that a test feeds the key to. Fixed in code, never registered with
//! Windows, and never in a hint list.

// -- Crate Imports --
use super::def::{Binding, Combo, KeyRef, Mods, Owner, Scope, ShortcutDef, Surface};

const MOVE: &[Combo] = &[Combo::bare(KeyRef::UpDown)];
const NEXT_PANEL: &[Combo] = &[Combo::with(Mods::CONTROL, KeyRef::Tab)];
const NUDGE: &[Combo] = &[Combo::with(Mods::ALT_SHIFT, KeyRef::Arrows)];

/// Every surface key, in the order a window's group lists them.
pub(crate) const SURFACE_KEYS: [ShortcutDef; 13] = [
    surface("start.open_result", Surface::Start, &[Combo::bare(KeyRef::Enter)]),
    surface("start.move", Surface::Start, MOVE),
    surface("start.back", Surface::Start, &[Combo::bare(KeyRef::Escape)]),
    surface("start.next_panel", Surface::Start, NEXT_PANEL),
    surface("start.rename", Surface::Start, &[Combo::bare(KeyRef::Function(2))]),
    surface("start.nudge", Surface::Start, NUDGE),
    surface("settings.find", Surface::Settings, &[Combo::with(Mods::CONTROL, KeyRef::Letter(b'F'))]),
    surface("settings.undo", Surface::Settings, &[Combo::with(Mods::CONTROL, KeyRef::Letter(b'Z'))]),
    surface("settings.redo", Surface::Settings, &[Combo::with(Mods::CONTROL, KeyRef::Letter(b'Y'))]),
    surface("settings.back", Surface::Settings, &[Combo::with(Mods::ALT, KeyRef::Left)]),
    surface("settings.forward", Surface::Settings, &[Combo::with(Mods::ALT, KeyRef::Right)]),
    surface("editor.duplicate", Surface::Editor, &[Combo::with(Mods::CONTROL, KeyRef::Letter(b'D'))]),
    surface("editor.close", Surface::Editor, &[Combo::with(Mods::CONTROL, KeyRef::Letter(b'W'))]),
];

const fn surface(id: &'static str, window: Surface, keys: &'static [Combo]) -> ShortcutDef {
    ShortcutDef { id, owner: Owner::Hexway, scope: Scope::Surface(window), keys, binding: Binding::Fixed, hint: None }
}
