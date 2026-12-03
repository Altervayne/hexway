//! Which window hides on an edge, answered by Hexway's tray itself. An app's
//! `ABM_GETAUTOHIDEBAR` (the primary screen) or `ABM_GETAUTOHIDEBAREX` (the
//! screen its rectangle names) reaches the tray window that holds the role.
//! Explorer's answer names its own hidden taskbar, set to auto-hide so it
//! reserves nothing, and many apps leave a maximized window's last row clear
//! for an edge that has an auto-hide bar. So the answer comes from Hexway's
//! own bars alone: the bar that pops out on that edge of that screen, or
//! none. Every other appbar message still goes to Explorer.

// -- Crate Imports --
use super::appbar_copy::{EDGE_AT, MESSAGE_AT, RECT_AT};
use super::wire::word_at;

/// `ABM_GETAUTOHIDEBAR` and `ABM_GETAUTOHIDEBAREX`.
const GET_AUTO_HIDE_BAR: u32 = 7;
const GET_AUTO_HIDE_BAR_EX: u32 = 11;

/// One of Hexway's bars holding an edge's auto-hide slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AutoHideSlot {
    /// The bar's window, as its handle bits.
    pub(crate) window: isize,
    /// The edge, as the shell numbers it (`ABE_LEFT` 0 to `ABE_BOTTOM` 3).
    pub(crate) edge: u32,
    /// The screen's rectangle: left, top, right, bottom.
    pub(crate) screen: (i32, i32, i32, i32),
}

/// Hexway's answer to the appbar copy `bytes` when it asks which window
/// hides on an edge; `None` for every other message and for a copy too short
/// to say, which keep going to Explorer.
pub(crate) fn auto_hide_answer(bytes: &[u8], slots: &[AutoHideSlot]) -> Option<isize> {
    let message = word_at(bytes, MESSAGE_AT)?;
    let edge = word_at(bytes, EDGE_AT)?;
    let point = match message {
        // The primary screen is the one whose top left is the origin.
        GET_AUTO_HIDE_BAR => (0, 0),
        GET_AUTO_HIDE_BAR_EX => {
            let side = |index: usize| word_at(bytes, RECT_AT + index * 4).map(|word| word as i32);
            centre((side(0)?, side(1)?, side(2)?, side(3)?))
        }
        _ => return None,
    };
    Some(auto_hide_bar(edge, point, slots))
}

/// The bar that hides on `edge` of the screen holding `point`, or zero.
fn auto_hide_bar(edge: u32, point: (i32, i32), slots: &[AutoHideSlot]) -> isize {
    slots
        .iter()
        .find(|slot| slot.edge == edge && holds(slot.screen, point))
        .map_or(0, |slot| slot.window)
}

/// The middle of `rect`, in 64-bit sums so no screen overflows.
fn centre((left, top, right, bottom): (i32, i32, i32, i32)) -> (i32, i32) {
    let middle = |low: i32, high: i32| ((i64::from(low) + i64::from(high)) / 2) as i32;
    (middle(left, right), middle(top, bottom))
}

/// Whether `screen` holds `point`; its right and bottom are outside it.
fn holds((left, top, right, bottom): (i32, i32, i32, i32), (x, y): (i32, i32)) -> bool {
    (left..right).contains(&x) && (top..bottom).contains(&y)
}
