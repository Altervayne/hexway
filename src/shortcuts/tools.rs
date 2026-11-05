//! The keys the screen tools answer while one is open: fixed in code, heard
//! by the overlay that has the keyboard, never registered with Windows, and
//! the mouse gestures they answer beside them. A hint's priority orders what
//! a narrow hint list drops first; priority 0 is never dropped: Esc, and the
//! gesture that is the tool's main action in each mode.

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

/// A mouse gesture a tool answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    Click,
    Drag,
    /// The wheel turning.
    Wheel,
}

/// A gesture a tool answers, with the hint it shows. It is no key: no
/// handler matches it, so the tools' own session code is its truth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PointerKey {
    pub(crate) id: &'static str,
    pub(crate) scope: ToolScope,
    pub(crate) pointer: Pointer,
    /// Shift is held with it.
    pub(crate) shift: bool,
    pub(crate) hint: Option<Hint>,
}

/// Every gesture, in hint order: the main action of each tool and mode first,
/// the rest after the keys.
pub(crate) const POINTER_KEYS: [PointerKey; 6] = [
    pointer("pointer.click_copy", ToolScope::Span, (Pointer::Click, false), hint(0, &[Mode::Spacing])),
    pointer("pointer.drag", ToolScope::Span, (Pointer::Drag, false), hint(0, &[Mode::Line])),
    pointer("pointer.drag_box", ToolScope::Span, (Pointer::Drag, false), hint(0, &[Mode::Box])),
    pointer("pointer.click_pick", ToolScope::Pick, (Pointer::Click, false), hint(0, &[])),
    pointer("pointer.shift_click", ToolScope::Pick, (Pointer::Click, true), hint(6, &[])),
    pointer("pointer.wheel", ToolScope::Both, (Pointer::Wheel, false), None),
];

const fn tool(id: &'static str, scope: ToolScope, keys: &'static [Combo], hint: Option<Hint>) -> ShortcutDef {
    ShortcutDef { id, owner: Owner::Hexpick, scope: Scope::Tool(scope), keys, binding: Binding::Fixed, hint }
}

const fn pointer(id: &'static str, scope: ToolScope, (pointer, shift): (Pointer, bool), hint: Option<Hint>) -> PointerKey {
    PointerKey { id, scope, pointer, shift, hint }
}

const fn hint(priority: u8, modes: &'static [Mode]) -> Option<Hint> {
    Some(Hint { priority, modes })
}
