//! What a drag or a resize says above the page: the merge ring (whole once
//! the hold is done, or one side of its trace while it runs), the chip under
//! the target ("Hold to group", then "Release to group"; "Hold to add" and
//! "Release to add" onto a group), the same chip again in the drag window so
//! it shows above the lifted tile, and the readout ("6 x 2") in the middle of
//! a group's, a label's or a tab panel's ghost while it is resized, over the
//! tab a panel cannot shrink past when there is one; and what a drag across
//! the side panel's seam does, or what it holds over why it is refused.
//! Chips are one shape: CaptionStrong on the control colour, 20 tall, padded
//! 8.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::start::Start;
use crate::ui::start::drag::MergeCue;
use crate::ui::start::layers_cue::{CHIP_HEIGHT, TWO_LINE_CUE, chip_rect, ring_of, ring_radius};
use crate::ui::start::side::SideCue;
use crate::ui::start::start_copy::{HOLD_TO_ADD, HOLD_TO_GROUP, RELEASE_TO_ADD, RELEASE_TO_GROUP, SIZE_READOUT};

/// A chip's padding each side of its words.
const CHIP_PADDING: f32 = 8.0;
/// A readout's second line, for what keeps a panel from shrinking.
const NOTE_LINE: f32 = 18.0;

impl Start {
    /// The merge ring round a target in `bounds`, 2 DIP of accent.
    pub(super) fn draw_merge_ring(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        self.draw_ring(context, palette, ring_of(bounds), ring_radius(self.style))
    }

    /// A ring, 2 DIP of accent, its corners `radius` round; square with none.
    pub(super) fn draw_ring(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        ring: LogicalRect,
        radius: f32,
    ) -> Result<(), RenderError> {
        let shape = match radius > 0.0 {
            true => Shape::RoundedRect { bounds: ring, radius },
            false => Shape::Rect(ring),
        };
        context.stroke_shape(&shape, 2.0, palette.accent)
    }

    /// One side of the trace: the whole ring, which its layer shows only
    /// along that side as it uncovers.
    pub(super) fn draw_trace(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        match self.trace() {
            Some(trace) => self.draw_ring(context, palette, trace.ring, trace.radius),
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
        let body = self.geometry().body;
        Some((chip_rect(bounds, width, body, self.size.width), words))
    }

    /// The chip's layer.
    pub(super) fn draw_cue_chip(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        if let Some(cue) = self.side_cue() {
            return self.draw_side_cue(context, palette, &cue);
        }
        match self.cue_chip(context) {
            Some((chip, words)) => self.draw_chip(context, palette, chip, words),
            None => Ok(()),
        }
    }

    /// A drag's cue across the seam: what it does, centred and kept inside
    /// Start; refused, its words dimmed over why, in the critical colour.
    fn draw_side_cue(&self, context: &mut RenderContext<'_>, palette: &Palette, cue: &SideCue) -> Result<(), RenderError> {
        let measure = |text: &str, style: TextStyle| (context.measure_text(text, style).width + CHIP_PADDING * 2.0).ceil();
        let width = measure(&cue.words, TextStyle::CaptionStrong).max(cue.refusal.map_or(0.0, |refusal| measure(refusal, TextStyle::Caption)));
        let left = (cue.centre - width / 2.0).round().clamp(8.0, (self.size.width - 8.0 - width).max(8.0));
        let height = if cue.refusal.is_some() { TWO_LINE_CUE } else { CHIP_HEIGHT };
        let chip = LogicalRect {
            left,
            top: cue.top,
            right: left + width,
            bottom: cue.top + height,
        };
        let Some(refusal) = cue.refusal else {
            return self.draw_chip(context, palette, chip, &cue.words);
        };
        self.draw_chip(context, palette, chip, "")?;
        let first = LogicalRect { top: cue.top + 2.0, bottom: cue.top + 18.0, ..chip };
        context.draw_text(&cue.words, TextStyle::CaptionStrong, first, palette.text_secondary, TextAlignment::Center)?;
        let second = LogicalRect { top: cue.top + 19.0, bottom: cue.top + 35.0, ..chip };
        context.draw_text(refusal, TextStyle::Caption, second, palette.status_critical, TextAlignment::Center)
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
        note: Option<&str>,
    ) -> Result<(), RenderError> {
        let palette = self.solid_palette(palette);
        let words = self.catalog.fill(SIZE_READOUT, [&columns.to_string(), &rows.to_string()]);
        let measure = |text: &str, style: TextStyle| (context.measure_text(text, style).width + CHIP_PADDING * 2.0).ceil();
        let width = measure(&words, TextStyle::CaptionStrong).max(note.map_or(0.0, |note| measure(note, TextStyle::Caption)));
        let height = if note.is_some() { CHIP_HEIGHT + NOTE_LINE } else { CHIP_HEIGHT };
        let center_x = (ghost.left + ghost.right) / 2.0;
        let left = (center_x - width / 2.0).round().clamp(8.0, (self.size.width - 8.0 - width).max(8.0));
        let top = ((ghost.top + ghost.bottom) / 2.0 - height / 2.0).round();
        let chip = LogicalRect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        let Some(note) = note else {
            return self.draw_chip(context, palette, chip, &words);
        };
        // The words keep the chip's first line; the note takes the second.
        self.draw_chip(context, palette, chip, "")?;
        let first = LogicalRect { bottom: top + CHIP_HEIGHT, ..chip };
        context.draw_text(&words, TextStyle::CaptionStrong, first, palette.text_primary, TextAlignment::Center)?;
        let second = LogicalRect { top: top + NOTE_LINE + 1.0, bottom: top + NOTE_LINE + 1.0 + 16.0, ..chip };
        context.draw_text(note, TextStyle::Caption, second, palette.status_critical, TextAlignment::Center)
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
