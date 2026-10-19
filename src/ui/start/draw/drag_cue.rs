//! What a drag or a resize says above the page: the merge ring (whole once
//! the hold is done, or one side of its trace while it runs), the chip under
//! the target ("Hold to group", then "Release to group"; "Hold to add" and
//! "Release to add" onto a group), the same chip again in the drag window so
//! it shows above the lifted tile, and the readout ("6 x 2") in the middle of
//! a group's or a label's ghost while it is resized. Chips are one shape:
//! CaptionStrong on the control colour, 20 tall, padded 8.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::start::Start;
use crate::ui::start::drag::MergeCue;
use crate::ui::start::geometry::StartGeometry;
use crate::ui::start::layers_cue::{CHIP_HEIGHT, chip_rect, ring_of, ring_radius};
use crate::ui::start::start_copy::{HOLD_TO_ADD, HOLD_TO_GROUP, RELEASE_TO_ADD, RELEASE_TO_GROUP, SIZE_READOUT};

/// A chip's padding each side of its words.
const CHIP_PADDING: f32 = 8.0;

impl Start {
    /// The merge ring round a target in `bounds`, 2 DIP of accent.
    pub(super) fn draw_merge_ring(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let ring = ring_of(bounds);
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: ring, radius: ring_radius(self.style) },
            BarStyle::Console => Shape::Rect(ring),
        };
        context.stroke_shape(&shape, 2.0, palette.accent)
    }

    /// One side of the trace: the whole ring, which its layer shows only
    /// along that side as it uncovers.
    pub(super) fn draw_trace(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        match self.merge_target() {
            Some((_, bounds)) => self.draw_merge_ring(context, palette, bounds),
            None => Ok(()),
        }
    }

    /// The words the cue's chip says for `cue`.
    fn cue_words(&self, cue: MergeCue) -> &'static str {
        let key = match (self.merges_into_group(cue), cue.ready) {
            (true, true) => RELEASE_TO_ADD,
            (true, false) => HOLD_TO_ADD,
            (false, true) => RELEASE_TO_GROUP,
            (false, false) => HOLD_TO_GROUP,
        };
        self.text(key)
    }

    /// The cue's chip and its words, where Start draws it.
    fn cue_chip(&self, context: &RenderContext<'_>) -> Option<(LogicalRect, &'static str)> {
        let (cue, bounds) = self.merge_target()?;
        let words = self.cue_words(cue);
        let width = (context.measure_text(words, TextStyle::CaptionStrong).width + CHIP_PADDING * 2.0).ceil();
        let body = StartGeometry::of(self.size).body;
        Some((chip_rect(bounds, width, body, self.size.width), words))
    }

    /// The chip's layer.
    pub(super) fn draw_cue_chip(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        match self.cue_chip(context) {
            Some((chip, words)) => self.draw_chip(context, palette, chip, words),
            None => Ok(()),
        }
    }

    /// The same chip in the drag window, whose lifted tile's box has its
    /// top-left at `origin` and is `lifted` in Start's DIPs.
    pub(super) fn draw_lifted_cue(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        origin: LogicalPoint,
        lifted: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some((chip, words)) = self.cue_chip(context) else {
            return Ok(());
        };
        let (across, down) = (origin.x - lifted.left, origin.y - lifted.top);
        let moved = LogicalRect {
            left: chip.left + across,
            top: chip.top + down,
            right: chip.right + across,
            bottom: chip.bottom + down,
        };
        self.draw_chip(context, palette, moved, words)
    }

    /// The readout centred in a resized group's or label's ghost.
    pub(super) fn draw_size_readout(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        ghost: LogicalRect,
        (columns, rows): (u32, u32),
    ) -> Result<(), RenderError> {
        let words = self.catalog.fill(SIZE_READOUT, [&columns.to_string(), &rows.to_string()]);
        let width = (context.measure_text(&words, TextStyle::CaptionStrong).width + CHIP_PADDING * 2.0).ceil();
        let center_x = (ghost.left + ghost.right) / 2.0;
        let left = (center_x - width / 2.0).round().clamp(8.0, (self.size.width - 8.0 - width).max(8.0));
        let top = ((ghost.top + ghost.bottom) / 2.0 - CHIP_HEIGHT / 2.0).round();
        let chip = LogicalRect {
            left,
            top,
            right: left + width,
            bottom: top + CHIP_HEIGHT,
        };
        self.draw_chip(context, palette, chip, &words)
    }

    /// A chip: its plate, round 10 on premium, chamfered 4 on console, and
    /// its words.
    fn draw_chip(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        chip: LogicalRect,
        words: &str,
    ) -> Result<(), RenderError> {
        let plate = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: chip, radius: CHIP_HEIGHT / 2.0 },
            BarStyle::Console => Shape::Chamfer { bounds: chip, cut: 4.0 },
        };
        context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
        context.draw_text(words, TextStyle::CaptionStrong, chip, palette.text_primary, TextAlignment::Center)
    }
}
