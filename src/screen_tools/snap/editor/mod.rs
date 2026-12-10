//! The model of a Hexsnap editor session, pure data and logic: the marks over
//! a still (`mark`), the document that holds them with its undo (`document`),
//! thinning a freehand stroke (`simplify`), the numbers on step badges
//! (`steps`), what lies under a point and the grips of a mark (`hit`), the
//! blocks of a pixelated region (`mosaic`), the parts of a recording kept
//! (`kept_ranges`), a video's crop (`video_crop`) and every cap (`limits`). Marks lie
//! in still pixels (`still`) and never name the bitmap, so the model draws on
//! nothing.
#![cfg_attr(not(test), expect(dead_code, reason = "no tool selects, moves or undoes in a document and nothing hit-tests one yet"))]

// Submodules.
pub(super) mod document;
pub(super) mod hit;
pub(super) mod kept_ranges;
pub(super) mod limits;
pub(super) mod mark;
pub(super) mod mosaic;
pub(super) mod simplify;
pub(super) mod steps;
pub(super) mod still;
pub(super) mod video_crop;

// What a window draws a document from.
pub(crate) use document::{Document, DocumentState, EditLabel};
pub(crate) use hit::{Handle, Hit, dragged, grip_shape_of, handles, hit_during as hit_at};
pub(crate) use kept_ranges::{KeptRanges, ms_of_tick, snap_ms, tick_of_ms};
pub(crate) use limits::{MAX_TEXT_CHARS, PixelLedger, Refusal};
pub(crate) use mark::{Mark, MarkId, MarkKind, MarkTag, TimeSpan, arrow_head};
pub(crate) use still::{StillPoint, StillRect};
pub(crate) use mosaic::BLOCK_SIZES;
#[cfg(test)]
pub(crate) use mosaic::blocks;
pub(crate) use mosaic::scaled_blocks;
