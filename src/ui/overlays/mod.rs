//! What a bar or a screen shows on its own, apart from the bar: the plate
//! Identify puts on each screen, the notice chips that float by a bar, the
//! line a popped-out bar leaves on its edge, and the ghost of a bar being
//! moved.

// Submodules.
mod bar_ghost;
mod edge_line;
mod identify;
mod notice_chip;
#[cfg(test)]
mod notice_budget_tests;

pub use bar_ghost::draw_bar_ghost;
pub use edge_line::{EDGE_LINE_BAND, EdgeLine, draw_edge_line};
pub use identify::{IDENTIFY_MARGIN, IDENTIFY_PLATE, draw_identify};
pub use notice_chip::{NoticeButton, NoticeChip};
