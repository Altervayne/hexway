//! The safe pointer-event vocabulary the layers above consume. Mouse messages
//! reach the window procedure as raw `WPARAM`/`LPARAM` in physical client pixels;
//! the boundary decodes them into these windows-rs-free types and hands them up
//! through `WindowEventHandler`, so no message decoding leaks past `platform`.

// ################
// # Pointer point #
// ################

/// A pointer position in physical client pixels. Signed, because a captured drag
/// and the multi-monitor virtual desktop both carry coordinates outside the
/// client area — on either side of zero — so an unsigned type would wrap them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

// ###############
// # Mouse button #
// ###############

/// A mouse button carried by a press or release. Only the left button is
/// delivered today; naming it keeps the event shape stable when more arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
}

// ##############
// # Mouse event #
// ##############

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
}
