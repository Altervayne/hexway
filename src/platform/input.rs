//! The safe pointer-event vocabulary the layers above consume. Mouse messages
//! reach the window procedure as raw `WPARAM`/`LPARAM` in physical client pixels;
//! the boundary decodes them into these windows-rs-free types and hands them up
//! through `WindowEventHandler`, so no message decoding leaks past `platform`.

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

// ################
// # Mouse button #
// ################

/// A mouse button carried by a press or release. The left button delivers
/// both; the right and middle buttons deliver their press only, which is all a
/// bar needs of them (a press on a bar dismisses the hub).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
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
    },
    Released {
        button: MouseButton,
        position: PhysicalPoint,
    },
    /// A wheel notch. `delta` is the signed wheel movement (one detent is `120`,
    /// positive away from the user); the hub scrolls its list by it. `position` is
    /// carried for completeness but is *screen*-space, not client-space like the
    /// other variants; the hub uses `delta` alone.
    Wheel {
        delta: i32,
        position: PhysicalPoint,
    },
}

// ###############
// # Command key #
// ###############

/// A non-text key the boundary recognizes as a command rather than input. These
/// five are the only virtual keys the hub acts on; every other key falls through
/// to default processing so it still produces its text `WM_CHAR`. `Backspace` is
/// a command (it edits the query) rather than a character, so it lives here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    ArrowUp,
    ArrowDown,
    Backspace,
}

// #############
// # Key event #
// #############

/// A single keyboard interaction delivered to `on_key_input`. `Character` carries
/// a resolved printable scalar (layout- and dead-key-aware, from `WM_CHAR`);
/// `Pressed` carries a recognized command key (from `WM_KEYDOWN`). The split keeps
/// text entry and command handling on the two message arms that resolve each
/// correctly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    Character(char),
    Pressed(Key),
}
