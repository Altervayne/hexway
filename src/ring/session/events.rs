//! The session's vocabulary: what a ring holds, what happens to it and what it
//! answers.

// -- Crate Imports --
use super::super::geometry::Point;

/// A slot that opens nothing further.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leaf {
    /// Keeps its place and cannot be aimed.
    Empty,
    Ready,
    /// Gone or unavailable: aimed, never run.
    #[cfg_attr(not(test), expect(dead_code, reason = "no item is known to be gone yet"))]
    Off,
}

/// A slot of the first ring. A second ring holds leaves only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Leaf(Leaf),
    #[cfg_attr(not(test), expect(dead_code, reason = "no second ring opens yet"))]
    Second(Vec<Leaf>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Left,
    Right,
    Up,
    Down,
    Enter,
    Escape,
    Backspace,
    /// The number drawn beside a slot, from 1.
    Digit(u8),
    /// Any key that is neither a modifier nor the ring's shortcut.
    Other,
}

/// Positions are the pointer's, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Event {
    /// The shortcut or button that opened the ring went down again.
    Press,
    /// It came up.
    Release(Point),
    Move(Point),
    /// A click of the main button.
    Click(Point),
    Key(Key),
    /// The pointer left the ring's screen.
    Leave,
    /// Anything else that ends a ring, such as a right click, a lock or a
    /// display change.
    Dismiss,
}

/// What was picked: a slot of the first ring, and the slot of its second ring
/// when it has one. Both count from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) slot: usize,
    pub(crate) inner: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Answer {
    Nothing,
    Redraw,
    /// A second ring opened or closed: draw again and move the pointer by this
    /// much.
    Moved(Point),
    /// Close the ring, then run this.
    Run(Choice),
    /// Close the ring and run nothing.
    Close,
}
