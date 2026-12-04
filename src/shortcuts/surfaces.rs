//! The keys Hexway's own windows answer while they have the keyboard: a
//! curated few of the many a window hears, each one a handler in that window
//! that a test feeds the key to. Fixed in code and never registered with
//! Windows. The converter's are also its hint row's: its key hints read these
//! entries, in this order, and a lower priority is kept longer when the row is
//! too narrow for them all.

// -- Crate Imports --
use super::def::{Binding, Combo, Hint, KeyRef, Mods, Owner, Scope, ShortcutDef, Surface};

const MOVE: &[Combo] = &[Combo::bare(KeyRef::UpDown)];
const NEXT_PANEL: &[Combo] = &[Combo::with(Mods::CONTROL, KeyRef::Tab)];
const NUDGE: &[Combo] = &[Combo::with(Mods::ALT_SHIFT, KeyRef::Arrows)];

/// Every surface key, in the order a window's group lists them.
pub(crate) const SURFACE_KEYS: [ShortcutDef; 28] = [
    surface("start.open_result", Surface::Start, &[Combo::bare(KeyRef::Enter)]),
    surface("start.open_converter", Surface::Start, &[Combo::with(Mods::CONTROL, KeyRef::Enter)]),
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
    surface("video.play", Surface::Video, &[Combo::bare(KeyRef::Space)]),
    surface("video.step", Surface::Video, &[Combo::bare(KeyRef::Left), Combo::bare(KeyRef::Right)]),
    surface("video.jump", Surface::Video, &[Combo::with(Mods::SHIFT, KeyRef::Left), Combo::with(Mods::SHIFT, KeyRef::Right)]),
    surface("video.to_start", Surface::Video, &[Combo::bare(KeyRef::Home)]),
    surface("video.to_end", Surface::Video, &[Combo::bare(KeyRef::End)]),
    surface("video.mark_in", Surface::Video, &[Combo::bare(KeyRef::Letter(b'I'))]),
    surface("video.mark_out", Surface::Video, &[Combo::bare(KeyRef::Letter(b'O'))]),
    surface("video.cut", Surface::Video, &[Combo::bare(KeyRef::Letter(b'X'))]),
    surface("video.mute", Surface::Video, &[Combo::bare(KeyRef::Letter(b'M'))]),
    hinted("converter.close", &[Combo::bare(KeyRef::Escape)], 0),
    hinted("converter.copy", &[Combo::bare(KeyRef::Enter)], 1),
    hinted("converter.swap", &[Combo::with(Mods::CONTROL_SHIFT, KeyRef::Letter(b'S'))], 2),
    hinted("converter.category", &[Combo::with(Mods::CONTROL, KeyRef::UpDown)], 3),
    surface("converter.search", Surface::Converter, &[Combo::with(Mods::CONTROL, KeyRef::Letter(b'F'))]),
];

const fn surface(id: &'static str, window: Surface, keys: &'static [Combo]) -> ShortcutDef {
    ShortcutDef { id, owner: Owner::Hexway, scope: Scope::Surface(window), keys, binding: Binding::Fixed, hint: None }
}

/// A converter key its hint row shows, `priority` 0 never dropped.
const fn hinted(id: &'static str, keys: &'static [Combo], priority: u8) -> ShortcutDef {
    let hint = Hint { priority, modes: &[], stages: &[], kept: &[] };
    ShortcutDef { hint: Some(hint), ..surface(id, Surface::Converter, keys) }
}
