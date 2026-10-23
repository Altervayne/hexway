//! Hives on the bar: what a hive's button shows, as the application
//! describes it, and how it is drawn. A hive rides at the head of the window
//! list, so hover, press, the active line, previews and the overflow rule
//! are the list's own.

// Submodules.
mod hive_button;
mod hive_parts;
mod monogram;
mod outer_marks;

pub(super) use hive_button::draw_hive_button;
pub(super) use hive_parts::{expand_cell, tab_rect};
pub(in crate::ui) use hive_parts::draw_hive_mark;
pub use monogram::hive_monograms;

/// One member's mark on a hive's button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiveSegment {
    Open,
    Closed,
    /// Open, but Hexway cannot arrange it: on another desktop, not
    /// responding, or run as administrator.
    Unreachable,
}

/// What a hive's button shows besides the list's own marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiveFace {
    /// One or two letters: its own, or its monogram.
    pub monogram: String,
    /// Its own glyph, by token, in place of the letters.
    pub glyph: Option<String>,
    /// The hive's object colour, by name or `#RRGGBB`.
    pub color: Option<String>,
    /// One per member, up to five.
    pub segments: Vec<HiveSegment>,
    /// Open and all, while some members are closed and some open.
    pub count: Option<(usize, usize)>,
    /// An open member stands elsewhere than the hive saved.
    pub changed: bool,
}
