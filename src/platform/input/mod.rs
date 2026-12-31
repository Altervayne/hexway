//! The safe input vocabulary the layers above consume. Mouse and keyboard
//! messages reach the window procedure as raw `WPARAM`/`LPARAM`; the boundary
//! decodes them into these windows-rs-free types and hands them up through
//! `WindowEventHandler`, so no message decoding leaks past `platform`.

// Submodules.
pub(super) mod click_trace;
mod key_capture;
pub(super) mod key_decode;
pub(super) mod messages;
pub(super) mod mouse_decode;
pub(super) mod navigation_buttons;
mod pointer_shape;

// #################
// # Pointer point #
// #################

/// A pointer position in physical client pixels. Signed, because a captured drag
/// and the multi-monitor virtual desktop both carry coordinates outside the
/// client area, on either side of zero, so an unsigned type would wrap them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

// #############
// # Own input #
// #############

/// The extra information on every key and button Hexway injects itself, so a
/// hook of its own on another thread knows them.
pub(super) const OWN_INPUT_MARK: usize = 0x4858_5759;

// ################
// # Mouse button #
// ################

/// A mouse button carried by a press or release. Every button delivers both,
/// so a click on any of them is a press and a release on the same target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

// #####################
// # Pointer modifiers #
// #####################

/// The keys held when a pointer button or the wheel moved: Shift+click and
/// Ctrl+click mean something of their own, and Ctrl+wheel flips pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PointerModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

/// What produced a press: a mouse, or a pen or a finger the system turned into
/// mouse messages. A press held still means something different for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerKind {
    #[default]
    Mouse,
    Pen,
    Touch,
}

// ###############
// # Mouse event #
// ###############

/// A single pointer interaction delivered to `on_mouse_input`. One kind per Win32
/// mouse message the boundary recognizes, so the layer above routes them all
/// through a single handler method and the kind-set can grow without reshaping
/// the trait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseEvent {
    Moved {
        position: PhysicalPoint,
    },
    Exited,
    Pressed {
        button: MouseButton,
        position: PhysicalPoint,
        modifiers: PointerModifiers,
        kind: PointerKind,
        /// The Windows shell surface that was in front when this press's
        /// click took the foreground for a bar; `None` for any other press.
        front: Option<super::foreign::ShellSurfaceKind>,
    },
    Released {
        button: MouseButton,
        position: PhysicalPoint,
        modifiers: PointerModifiers,
    },
    /// A wheel notch. `delta` is the signed wheel movement (one detent is `120`,
    /// positive away from the user). `position` is client-space, as for every
    /// other variant.
    Wheel {
        delta: i32,
        position: PhysicalPoint,
        modifiers: PointerModifiers,
    },
    /// The window lost the pointer capture a press took: another window took
    /// it, or Alt+Tab moved on. A release of our own arrives before this.
    CaptureLost,
}

// #################
// # Pointer shape #
// #################

/// The shape the pointer takes over a point of a window's client area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointerShape {
    #[default]
    Arrow,
    /// The I-beam, over text that can be typed in.
    Text,
    /// The crosshair, over a screen tool's frozen screen.
    Cross,
    /// Four arrows, over an area that moves whole.
    Move,
    /// Arrows left and right, over a vertical side.
    ResizeHorizontal,
    /// Arrows up and down, over a horizontal side.
    ResizeVertical,
    /// Arrows from the top left to the bottom right.
    ResizeNwSe,
    /// Arrows from the top right to the bottom left.
    ResizeNeSw,
}

// ###############
// # Command key #
// ###############

/// A non-text key the boundary recognizes as a command rather than input. Every
/// other key falls through to default processing so it still produces its text
/// `WM_CHAR`. `Letter` is a letter pressed with Ctrl and without Alt: AltGr
/// arrives as Ctrl+Alt, and AltGr with a letter types a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    PageUp,
    PageDown,
    Tab,
    Backspace,
    Delete,
    Insert,
    F2,
    /// F3: find.
    F3,
    /// F10, a command only with Shift: the context menu.
    F10,
    /// The context-menu key.
    Apps,
    /// Space, a command only with Ctrl and without Alt.
    Space,
    /// Plus and minus, commands only with Ctrl and without Alt.
    Plus,
    Minus,
    /// An upper-case ASCII letter, with Ctrl held.
    Letter(char),
    /// A top-row number key, 0 to 9, with Ctrl held and Alt not: Ctrl+0 and
    /// Ctrl+1 set the Hexsnap editor's zoom.
    ControlDigit(u8),
    /// A top-row number key, 0 to 9, by its place whatever the layout types
    /// on it; in a screen tool's overlay only.
    Digit(u8),
    /// Ctrl on its own, going down or up; in a screen tool's overlay only,
    /// where what Ctrl inverts shows while it is held.
    Control,
    /// Shift on its own, going down or up; in the settings role's windows
    /// only, where a Hexsnap editor follows it during a drag.
    Shift,
    /// A character typed fresh, not by auto-repeat, heard ahead of its
    /// `Character`, in the settings role's windows only: a Hexsnap editor
    /// tells a new letter from one held down from the capture.
    Typing,
    /// Back and Forward from a mouse's side buttons or a keyboard's Browser
    /// keys, in the settings window only.
    GoBack,
    GoForward,
}

/// The modifiers held when a command key went down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

// #############
// # Key event #
// #############

/// A single keyboard interaction delivered to `on_key_input`. `Character` carries
/// a resolved printable scalar (layout- and dead-key-aware, from `WM_CHAR`);
/// `Pressed` carries a recognized command key (from `WM_KEYDOWN`), and
/// `Released` the same key coming up (from `WM_KEYUP`). The split keeps text
/// entry and command handling on the message arms that resolve each correctly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    Character(char),
    Pressed {
        key: Key,
        modifiers: KeyModifiers,
        /// The keyboard's auto-repeat of a key already down, not a new press.
        repeat: bool,
    },
    Released {
        key: Key,
    },
    /// A key going down or up in a window recording a shortcut.
    Captured(CapturedKey),
}

/// What a key is, as a recorded shortcut reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawKey {
    /// Shift, Ctrl, Alt or a Win key.
    Modifier,
    /// An upper-case ASCII letter.
    Letter(u8),
    /// An ASCII digit.
    Digit(u8),
    /// F1 to F24.
    Function(u8),
    Space,
    Escape,
    Tab,
    /// Enter.
    Command,
    Backspace,
    Up,
    Down,
    Left,
    Right,
    /// `+` (or `=` on the same key), on the main row or the number pad.
    Plus,
    /// `-`, on the main row or the number pad.
    Minus,
    PrintScreen,
    Other,
}

/// A key in a window recording a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapturedKey {
    pub key: RawKey,
    pub modifiers: KeyModifiers,
    /// A Win key is down.
    pub windows: bool,
    pub released: bool,
}
