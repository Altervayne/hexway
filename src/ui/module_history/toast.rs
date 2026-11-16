//! What the history window's foot says and where: a removal held for Undo,
//! with how many entries it took, its Undo, and a line along its foot that
//! drains as its time runs; and the notices of what went to the Recycle Bin
//! and what was kept (files not deleted, a removal the history could not
//! write). Each is a chip 32 high, centred over the foot of the area it is
//! given (the main area, or what an open sheet leaves of it), 12 above it;
//! each notice sits 8 above the chip before it.

// -- Crate Imports --
use super::state::HistoryWindowState;
use crate::render::LogicalRect;

/// The chip's height, its room above the main area's foot, and the room
/// between two chips.
const CHIP_HEIGHT: f32 = 32.0;
const CHIP_BOTTOM: f32 = 12.0;
const CHIP_GAP: f32 = 8.0;
/// The room before the words, between the words and Undo, and after Undo.
pub(super) const CHIP_LEFT: f32 = 12.0;
pub(super) const CHIP_WORDS_GAP: f32 = 10.0;
pub(super) const CHIP_RIGHT: f32 = 6.0;
/// Undo's plate: its height and the room each side of its word.
pub(super) const UNDO_HEIGHT: f32 = 20.0;
pub(super) const UNDO_PADDING: f32 = 6.0;
/// The drain line along the chip's foot.
pub(super) const DRAIN: f32 = 2.0;

/// What the window's foot says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistoryToast {
    /// How many entries the removal held for Undo took, and the share of its
    /// time left, from 1 down to 0.
    pub removed: Option<(usize, f32)>,
    /// The notices, oldest first, each over the one before.
    pub notices: Vec<HistoryNotice>,
}

/// What a notice says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryNotice {
    /// This many files went to the Recycle Bin, their entries with them.
    Recycled(usize),
    /// This many files did not go to the Recycle Bin; their entries stay.
    NotDeleted(usize),
    /// The history could not be written: what was removed shows again.
    NotRemoved,
}

impl HistoryWindowState {
    /// What the foot says now.
    pub(in crate::ui) fn toast(&self) -> &HistoryToast {
        &self.toast
    }

    /// Take what the foot says. Whether it changed.
    pub(in crate::ui) fn set_toast(&mut self, toast: HistoryToast) -> bool {
        let changed = self.toast != toast;
        self.toast = toast;
        changed
    }
}

/// The chip `width` wide at `level` over the foot of `main`, 0 the lowest,
/// never wider than the main area leaves.
pub(super) fn chip_rect(main: LogicalRect, width: f32, level: usize) -> LogicalRect {
    let width = width.min(main.width() - 2.0 * CHIP_BOTTOM).max(0.0).round();
    let left = ((main.left + main.right - width) / 2.0).round();
    let bottom = main.bottom - CHIP_BOTTOM - level as f32 * (CHIP_HEIGHT + CHIP_GAP);
    LogicalRect { left, top: bottom - CHIP_HEIGHT, right: left + width, bottom }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::chip_rect;
    use crate::render::LogicalRect;

    #[test]
    fn a_chip_is_32_high_centred_12_over_the_foot_and_a_second_stacks_8_above() {
        let main = LogicalRect { left: 193.0, top: 40.0, right: 880.0, bottom: 600.0 };
        let low = chip_rect(main, 241.0, 0);
        assert_eq!((low.bottom, low.height(), low.width()), (588.0, 32.0, 241.0));
        assert!(((low.left + low.right) / 2.0 - 536.5).abs() <= 0.5, "centred in the main area: {low:?}");
        let high = chip_rect(main, 200.0, 1);
        assert_eq!(high.bottom, low.top - 8.0);
        let wide = chip_rect(main, 2000.0, 0);
        assert!(wide.left >= main.left + 12.0 && wide.right <= main.right - 12.0, "never wider than the main area: {wide:?}");
    }
}
