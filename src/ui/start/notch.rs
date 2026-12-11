//! What the notch asks of Start's window: how far the account's avatar
//! hangs above the frame for a layout, and, in the open Start, the bite out
//! of the frame (its shadow takes the same) and the avatar's box, the only
//! part of the margin above the frame that takes the pointer. Frame DIPs.

// -- Crate Imports --
use super::Start;
use super::account_head::HeadGeometry;
use crate::config::{AccountLayout, NotchSize};
use crate::render::LogicalRect;

/// How far `layout`'s avatar hangs above Start's frame with the notch's
/// picture `notch_size`: the margin Start's window grows by over the frame's
/// top edge.
pub fn head_overhang(layout: AccountLayout, notch_size: NotchSize) -> f32 {
    HeadGeometry::of(layout, notch_size, 0.0, 0.0).overhang
}

impl Start {
    /// The notch's bite out of the frame's top edge; none without a notch.
    pub fn notch_bite(&self) -> Option<LogicalRect> {
        self.account_head().bite
    }

    /// The avatar's box where it hangs above the frame; none when nothing
    /// does.
    pub fn notch_avatar(&self) -> Option<LogicalRect> {
        let head = self.account_head();
        (head.overhang > 0.0).then_some(head.avatar)
    }
}
