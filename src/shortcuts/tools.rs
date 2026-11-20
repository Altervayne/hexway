//! The keys the screen tools answer while one is open: fixed in code, heard
//! by the overlay that has the keyboard, never registered with Windows, and
//! the mouse gestures they answer beside them. A hint's priority orders what
//! a narrow hint list drops first; priority 0 is never dropped: Esc, and the
//! gesture that is the tool's main action in each mode. Hexsnap's overlay
//! has its own entries, Esc and the arrows among them, each shown where its
//! overlay stands.

// -- Crate Imports --
use super::def::{Binding, Combo, Hint, KeyRef, Mods, Owner, Scope, ShortcutDef, ToolScope};
use crate::screen_tools::Mode;
use crate::screen_tools::SnapStage;

const COPY: &[Combo] = &[Combo::bare(KeyRef::Enter), Combo::with(Mods::CONTROL, KeyRef::Letter(b'C'))];
const ZOOM: &[Combo] = &[Combo::bare(KeyRef::Plus), Combo::bare(KeyRef::Minus)];
const PICK: &[Combo] = &[Combo::bare(KeyRef::Enter), Combo::bare(KeyRef::Space)];
const LEVEL: &[Combo] = &[Combo::bare(KeyRef::PageUp), Combo::bare(KeyRef::PageDown)];
/// The top row's first five keys by their place: the mode at that place.
const PLACES: &[Combo] = &[
    Combo::by_place(KeyRef::Digit(1)),
    Combo::by_place(KeyRef::Digit(2)),
    Combo::by_place(KeyRef::Digit(3)),
    Combo::by_place(KeyRef::Digit(4)),
    Combo::by_place(KeyRef::Digit(5)),
];

/// Where Hexsnap's overlay stands.
const EVERY_STAGE: &[SnapStage] = &[
    SnapStage::AimWindow,
    SnapStage::AimElement,
    SnapStage::AimQuiet,
    SnapStage::Drawing,
    SnapStage::Anchored,
    SnapStage::WindowMode,
    SnapStage::ScreenMode,
    SnapStage::AllScreensMode,
    SnapStage::TextMode,
    SnapStage::HeldVideo,
    SnapStage::HeldPhoto,
    SnapStage::HeldText,
];
/// A dropped corner, and a held area: Enter takes it, the arrows move it.
const ANCHORED_OR_HELD: &[SnapStage] =
    &[SnapStage::Anchored, SnapStage::HeldVideo, SnapStage::HeldPhoto, SnapStage::HeldText];
/// Region with a level to step to.
const AIM_WITH_STEPS: &[SnapStage] = &[SnapStage::AimWindow, SnapStage::AimElement];
const AIM_AT_WINDOW: &[SnapStage] = &[SnapStage::AimWindow, SnapStage::AimQuiet];
const AIM: &[SnapStage] = &[SnapStage::AimWindow, SnapStage::AimElement, SnapStage::AimQuiet];
/// Where the loupe's key is hinted: while drawing and on a held area, which
/// it helps place.
const LOUPE_STAGES: &[SnapStage] = &[SnapStage::Drawing, SnapStage::HeldVideo, SnapStage::HeldPhoto, SnapStage::HeldText];
/// Ctrl's hint: dropped first while aiming, never while drawing, where it
/// is what the drag is about. A held area is pulled as a drawn one is,
/// except in Text. Ctrl inverts the remembered snapping mode, so its words
/// follow that mode.
const SKIP_SNAP_HINT: Option<Hint> = Some(Hint {
    priority: 5,
    modes: &[],
    stages: &[
        SnapStage::AimWindow,
        SnapStage::AimElement,
        SnapStage::AimQuiet,
        SnapStage::Drawing,
        SnapStage::HeldVideo,
        SnapStage::HeldPhoto,
    ],
    kept: &[SnapStage::Drawing],
});

/// Every tool key, in hint order.
pub(crate) const TOOL_KEYS: [ShortcutDef; 28] = [
    tool("tool.cancel", ToolScope::Both, &[Combo::bare(KeyRef::Escape)], hint(0, &[])),
    tool("span.copy", ToolScope::Span, COPY, hint(1, &[Mode::Line, Mode::Box])),
    tool("tool.move", ToolScope::Both, &[Combo::bare(KeyRef::Arrows)], hint(2, &[])),
    tool("tool.move_far", ToolScope::Both, &[Combo::with(Mods::SHIFT, KeyRef::Arrows)], hint(4, &[Mode::Spacing])),
    tool("span.next_mode", ToolScope::Span, &[Combo::bare(KeyRef::Tab)], hint(3, &[])),
    tool("span.spacing", ToolScope::Span, &[Combo::by_place(KeyRef::Digit(1))], None),
    tool("span.line", ToolScope::Span, &[Combo::by_place(KeyRef::Digit(2))], None),
    tool("span.box", ToolScope::Span, &[Combo::by_place(KeyRef::Digit(3))], None),
    tool("span.snap", ToolScope::Span, &[Combo::bare(KeyRef::Letter(b'S'))], hint(5, &[])),
    // Held, it inverts the remembered mode: listed where an end can snap.
    tool("span.skip_snap", ToolScope::Span, &[Combo::bare(KeyRef::Control)], hint(7, &[Mode::Line, Mode::Box])),
    tool("span.loupe", ToolScope::Span, &[Combo::bare(KeyRef::Letter(b'L'))], hint(6, &[Mode::Spacing])),
    tool("tool.zoom", ToolScope::Both, ZOOM, None),
    tool("pick.pick", ToolScope::Pick, PICK, None),
    tool("pick.refresh", ToolScope::Pick, &[Combo::bare(KeyRef::Letter(b'R'))], hint(5, &[])),
    snap("snap.cancel", &[Combo::bare(KeyRef::Escape)], snap_hint(0, EVERY_STAGE)),
    snap("snap.capture", &[Combo::bare(KeyRef::Enter)], snap_hint(1, ANCHORED_OR_HELD)),
    snap("snap.move", &[Combo::bare(KeyRef::Arrows)], snap_hint(2, ANCHORED_OR_HELD)),
    snap("snap.move_far", &[Combo::with(Mods::SHIFT, KeyRef::Arrows)], snap_hint(4, ANCHORED_OR_HELD)),
    snap("snap.next_mode", &[Combo::bare(KeyRef::Tab)], snap_hint(3, &[SnapStage::WindowMode])),
    snap("snap.previous_mode", &[Combo::with(Mods::SHIFT, KeyRef::Tab)], None),
    snap("snap.mode", PLACES, None),
    snap("snap.kind", &[Combo::bare(KeyRef::Letter(b'V'))], None),
    snap("snap.snap", &[Combo::bare(KeyRef::Letter(b'S'))], None),
    // Shown as two items, each key with the wheel turned its way: Page Up
    // steps out and Page Down in, the second dropped before the first.
    snap("snap.level", LEVEL, snap_hint(3, AIM_WITH_STEPS)),
    snap("snap.skip_snap", &[Combo::bare(KeyRef::Control)], SKIP_SNAP_HINT),
    snap("snap.anchor", &[Combo::bare(KeyRef::Space)], snap_hint(6, &[SnapStage::Drawing])),
    snap("snap.loupe", &[Combo::bare(KeyRef::Letter(b'L'))], snap_hint(7, LOUPE_STAGES)),
    snap("snap.zoom", ZOOM, None),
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
pub(crate) const POINTER_KEYS: [PointerKey; 14] = [
    pointer("pointer.click_copy", ToolScope::Span, (Pointer::Click, false), hint(0, &[Mode::Spacing])),
    pointer("pointer.drag", ToolScope::Span, (Pointer::Drag, false), hint(0, &[Mode::Line])),
    pointer("pointer.drag_box", ToolScope::Span, (Pointer::Drag, false), hint(0, &[Mode::Box])),
    pointer("pointer.click_pick", ToolScope::Pick, (Pointer::Click, false), hint(0, &[])),
    pointer("pointer.shift_click", ToolScope::Pick, (Pointer::Click, true), hint(6, &[])),
    pointer("pointer.wheel", ToolScope::Both, (Pointer::Wheel, false), None),
    pointer("snap.click_window", ToolScope::Snap, (Pointer::Click, false), snap_hint(0, AIM_AT_WINDOW)),
    pointer("snap.click_control", ToolScope::Snap, (Pointer::Click, false), snap_hint(0, &[SnapStage::AimElement])),
    pointer("snap.click_whole_window", ToolScope::Snap, (Pointer::Click, false), snap_hint(0, &[SnapStage::WindowMode])),
    pointer("snap.click_screen", ToolScope::Snap, (Pointer::Click, false), snap_hint(0, &[SnapStage::ScreenMode])),
    pointer("snap.click_all_screens", ToolScope::Snap, (Pointer::Click, false), snap_hint(0, &[SnapStage::AllScreensMode])),
    pointer("snap.drag_text", ToolScope::Snap, (Pointer::Drag, false), snap_hint(0, &[SnapStage::TextMode])),
    // Hinted with the Page keys it matches (`snap.level`).
    pointer("snap.wheel", ToolScope::Snap, (Pointer::Wheel, false), None),
    pointer("snap.drag", ToolScope::Snap, (Pointer::Drag, false), snap_hint(0, AIM)),
];

const fn tool(id: &'static str, scope: ToolScope, keys: &'static [Combo], hint: Option<Hint>) -> ShortcutDef {
    ShortcutDef { id, owner: Owner::Hexpick, scope: Scope::Tool(scope), keys, binding: Binding::Fixed, hint }
}

/// A key of Hexsnap's overlay.
const fn snap(id: &'static str, keys: &'static [Combo], hint: Option<Hint>) -> ShortcutDef {
    ShortcutDef { id, owner: Owner::Hexsnap, scope: Scope::Tool(ToolScope::Snap), keys, binding: Binding::Fixed, hint }
}

const fn pointer(id: &'static str, scope: ToolScope, (pointer, shift): (Pointer, bool), hint: Option<Hint>) -> PointerKey {
    PointerKey { id, scope, pointer, shift, hint }
}

const fn hint(priority: u8, modes: &'static [Mode]) -> Option<Hint> {
    Some(Hint { priority, modes, stages: &[], kept: &[] })
}

/// A hint of Hexsnap's, shown in `stages`.
const fn snap_hint(priority: u8, stages: &'static [SnapStage]) -> Option<Hint> {
    Some(Hint { priority, modes: &[], stages, kept: &[] })
}
