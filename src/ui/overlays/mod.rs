//! What a bar or a screen shows on its own, apart from the bar: the plate
//! Identify puts on each screen, the notice chips that float by a bar, the
//! line a popped-out bar leaves on its edge, the ghost of a bar being moved,
//! and the banner of a tray icon's balloon when Windows could not show it.

// Submodules.
mod balloon_banner;
mod bar_ghost;
mod dock_line;
mod edge_line;
mod identify;
mod notice_chip;
#[cfg(test)]
mod notice_budget_tests;

pub use balloon_banner::{BalloonBanner, BannerPart};
pub use bar_ghost::draw_bar_ghost;
pub use dock_line::{DOCK_CALL_HOP, DOCK_LINE_AWAY, DOCK_LINE_BAND, DockLine, draw_dock_line};
pub use edge_line::{EDGE_LINE_BAND, EdgeLine, draw_edge_line};
pub use identify::{IDENTIFY_MARGIN, IDENTIFY_PLATE, draw_identify};
pub use notice_chip::{COUNT_MARK, NoticeButton, NoticeChip};
