//! The keys the screen tools answer while one is open: fixed in code, heard
//! by the overlay that has the keyboard, never registered with Windows. A
//! hint's priority orders what a narrow hint list drops first; Esc is never
//! dropped.

// -- Crate Imports --
use super::def::{Binding, Combo, Hint, KeyRef, Mods, Owner, Scope, ShortcutDef, ToolScope};
use crate::screen_tools::Mode;

const COPY: &[Combo] = &[Combo::bare(KeyRef::Enter), Combo::with(Mods::CONTROL, KeyRef::Letter(b'C'))];
const ZOOM: &[Combo] = &[Combo::bare(KeyRef::Plus), Combo::bare(KeyRef::Minus)];
const PICK: &[Combo] = &[Combo::bare(KeyRef::Enter), Combo::bare(KeyRef::Space)];

/// Every tool key, in hint order.
pub(crate) const TOOL_KEYS: [ShortcutDef; 13] = [
    tool("tool.cancel", ToolScope::Both, &[Combo::bare(KeyRef::Escape)], hint(0, &[])),
    tool("span.copy", ToolScope::Span, COPY, hint(1, &[Mode::Line, Mode::Box])),
    tool("tool.move", ToolScope::Both, &[Combo::bare(KeyRef::Arrows)], hint(2, &[])),
    tool("tool.move_far", ToolScope::Both, &[Combo::with(Mods::SHIFT, KeyRef::Arrows)], hint(4, &[Mode::Spacing])),
    tool("span.next_mode", ToolScope::Span, &[Combo::bare(KeyRef::Tab)], hint(3, &[])),
    tool("span.spacing", ToolScope::Span, &[Combo::by_place(KeyRef::Digit(1))], None),
    tool("span.line", ToolScope::Span, &[Combo::by_place(KeyRef::Digit(2))], None),
    tool("span.box", ToolScope::Span, &[Combo::by_place(KeyRef::Digit(3))], None),
    tool("span.snap", ToolScope::Span, &[Combo::bare(KeyRef::Letter(b'S'))], hint(5, &[])),
    tool("span.loupe", ToolScope::Span, &[Combo::bare(KeyRef::Letter(b'L'))], hint(6, &[Mode::Spacing])),
    tool("tool.zoom", ToolScope::Both, ZOOM, None),
    tool("pick.pick", ToolScope::Pick, PICK, None),
    tool("pick.refresh", ToolScope::Pick, &[Combo::bare(KeyRef::Letter(b'R'))], hint(5, &[])),
];

const fn tool(id: &'static str, scope: ToolScope, keys: &'static [Combo], hint: Option<Hint>) -> ShortcutDef {
    ShortcutDef { id, owner: Owner::Hexpick, scope: Scope::Tool(scope), keys, binding: Binding::Fixed, hint }
}

const fn hint(priority: u8, modes: &'static [Mode]) -> Option<Hint> {
    Some(Hint { priority, modes })
}
