//! The installer window's body, between the caption and the footer: a column
//! 32 DIP in from the sides with the heading, its lead lines, the page's
//! card, the progress bar with its step, and a failure's card. It scrolls
//! when the window is shorter than the page, with a thumb at its right, and
//! an info sheet that opens scrolls into view under its row. The focus ring
//! is drawn last, over whatever holds the focus.

// -- Crate Imports --
use super::InstallerView;
use super::page::{PageSpec, Part};
use super::target::{CheckId, Target};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{draw_focus_ring, wrap};

/// The column's inset from the sides, and its padding above and below.
const COLUMN_INSET: f32 = 32.0;
const COLUMN_PADDING: f32 = 24.0;
const HEADING_LINE: f32 = 28.0;
const BODY_LINE: f32 = 20.0;
const CAPTION_LINE: f32 = 16.0;
/// The gap over a card, over the progress bar, and over a failure's card.
const CARD_GAP: f32 = 16.0;
const PROGRESS_GAP: f32 = 24.0;
const PROGRESS_HEIGHT: f32 = 4.0;
/// The scroll thumb's width, its inset, and its shortest length.
const THUMB_WIDTH: f32 = 4.0;
const THUMB_INSET: f32 = 4.0;
const THUMB_LEAST: f32 = 24.0;

impl InstallerView {
    /// Draw the body inside its region, scrolled, and its thumb.
    pub(super) fn draw_body(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        spec: &PageSpec,
    ) -> Result<(), RenderError> {
        let body = self.body;
        let height = self.measure_body(context, spec);
        self.content_height = height;
        if let Some(check) = self.reveal.take() {
            self.reveal_row(context, spec, check);
        }
        self.scroll = self.scroll.clamp(0.0, self.scroll_limit()).round();
        context.with_clip(body, |context| self.draw_column(context, palette, spec))?;
        self.draw_thumb(context, palette)
    }

    /// The column's left and right edges.
    fn column(&self) -> (f32, f32) {
        (COLUMN_INSET, self.size.width - COLUMN_INSET)
    }

    /// How tall the column draws: what it takes at its width.
    fn measure_body(&self, context: &RenderContext<'_>, spec: &PageSpec) -> f32 {
        let (left, right) = self.column();
        let width = right - left;
        let lines = |text: &str, style: TextStyle| {
            let measure = |line: &str| context.measure_text(line, style).width;
            wrap(&measure, text, width).len() as f32
        };
        let mut height = COLUMN_PADDING + lines(&spec.heading, TextStyle::Heading).max(1.0) * HEADING_LINE;
        if !spec.leads.is_empty() {
            height += 8.0 + spec.leads.iter().map(|(text, _)| lines(text, TextStyle::Body) * BODY_LINE).sum::<f32>();
        }
        if !spec.card.is_empty() {
            height += CARD_GAP + self.card_height(context, &spec.card, width);
        }
        if let Some(progress) = &spec.progress {
            height += PROGRESS_GAP + PROGRESS_HEIGHT;
            for text in progress.step.iter().chain(&progress.note) {
                height += 8.0 + lines(text, TextStyle::Caption) * CAPTION_LINE;
            }
        }
        if !spec.failure.is_empty() {
            height += CARD_GAP + self.card_height(context, &spec.failure, width);
        }
        height + COLUMN_PADDING
    }

    fn card_height(&self, context: &RenderContext<'_>, parts: &[Part], width: f32) -> f32 {
        parts.iter().map(|part| self.part_height(context, part, width)).sum()
    }

    /// Draw the column, scrolled.
    fn draw_column(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        spec: &PageSpec,
    ) -> Result<(), RenderError> {
        let (left, right) = self.column();
        let width = right - left;
        let mut top = self.body.top - self.scroll + COLUMN_PADDING;
        let draw_wrapped = |context: &mut RenderContext<'_>, text: &str, (style, pitch, ink): (TextStyle, f32, Color), top: f32| {
            let measure = |line: &str| context.measure_text(line, style).width;
            let lines = wrap(&measure, text, width);
            for (index, line) in lines.iter().enumerate() {
                let line_top = top + index as f32 * pitch;
                let bounds = LogicalRect { left, top: line_top, right, bottom: line_top + pitch };
                context.draw_text(line, style, bounds, ink, TextAlignment::Leading)?;
            }
            Ok::<f32, RenderError>(top + lines.len().max(1) as f32 * pitch)
        };
        top = draw_wrapped(context, &spec.heading, (TextStyle::Heading, HEADING_LINE, palette.text_primary), top)?;
        if !spec.leads.is_empty() {
            top += 8.0;
            for (text, quiet) in &spec.leads {
                let ink = if *quiet { palette.text_secondary } else { palette.text_primary };
                top = draw_wrapped(context, text, (TextStyle::Body, BODY_LINE, ink), top)?;
            }
        }
        if !spec.card.is_empty() {
            top = self.draw_card(context, palette, &spec.card, top + CARD_GAP)?;
        }
        if let Some(progress) = &spec.progress {
            top += PROGRESS_GAP;
            self.draw_progress(context, palette, progress.fraction, LogicalRect {
                left,
                top,
                right,
                bottom: top + PROGRESS_HEIGHT,
            })?;
            top += PROGRESS_HEIGHT;
            for text in progress.step.iter().chain(&progress.note) {
                let style = (TextStyle::Caption, CAPTION_LINE, palette.text_secondary);
                top = draw_wrapped(context, text, style, top + 8.0)?;
            }
        }
        if !spec.failure.is_empty() {
            self.draw_card(context, palette, &spec.failure, top + CARD_GAP)?;
        }
        Ok(())
    }

    /// A card of `parts` from `top`, a rule between each two. Returns its
    /// bottom.
    fn draw_card(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        parts: &[Part],
        top: f32,
    ) -> Result<f32, RenderError> {
        let (left, right) = self.column();
        let heights: Vec<f32> = parts.iter().map(|part| self.part_height(context, part, right - left)).collect();
        let bounds = LogicalRect { left, top, right, bottom: top + heights.iter().sum::<f32>() };
        let (card, outline) = match self.style {
            BarStyle::Premium => (Shape::RoundedRect { bounds, radius: 8.0 }, palette.stroke_subtle),
            BarStyle::Console => (Shape::Chamfer { bounds, cut: 8.0 }, palette.stroke_strong),
        };
        context.fill_shape(&card, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&card, outline)?;
        let mut part_top = top;
        for (index, (part, height)) in parts.iter().zip(heights).enumerate() {
            if index > 0 {
                let pixel = context.dpi_scale().device_pixel();
                let rule = LogicalRect { left: left + 16.0, top: part_top, right: right - 16.0, bottom: part_top + pixel };
                context.fill_rect(rule, palette.stroke_subtle)?;
            }
            let part_bounds = LogicalRect { left, top: part_top, right, bottom: part_top + height };
            self.draw_part(context, palette, part, part_bounds)?;
            part_top += height;
        }
        Ok(bounds.bottom)
    }

    /// The progress bar: the meter's track, the accent filling `fraction`
    /// of it, its end on a device pixel.
    fn draw_progress(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        fraction: f32,
        track: LogicalRect,
    ) -> Result<(), RenderError> {
        context.fill_shape(&self.plate(track, 2.0), Fill::Solid(palette.meter_track))?;
        let scale = context.dpi_scale();
        let end = scale.snap(track.left + track.width() * fraction.clamp(0.0, 1.0));
        if end > track.left {
            let fill = LogicalRect { right: end, ..track };
            context.fill_shape(&self.plate(fill, 2.0), Fill::Solid(palette.accent))?;
        }
        Ok(())
    }

    /// The thumb, while the body overflows.
    fn draw_thumb(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let limit = self.scroll_limit();
        if limit <= 0.0 {
            return Ok(());
        }
        let room = self.body.height();
        let length = (room * room / self.content_height).max(THUMB_LEAST);
        let top = self.body.top + THUMB_INSET + (room - THUMB_INSET * 2.0 - length) * (self.scroll / limit);
        let right = self.size.width - THUMB_INSET;
        let thumb = LogicalRect { left: right - THUMB_WIDTH, top, right, bottom: top + length };
        context.fill_shape(&self.plate(thumb, 2.0), Fill::Solid(palette.stroke_strong))
    }

    /// Scroll, when it does not yet, so the row of `check` shows with what is
    /// open under it: its sheet, and the box in line with its words. The row's
    /// label stays in sight.
    fn reveal_row(&mut self, context: &RenderContext<'_>, spec: &PageSpec, check: CheckId) {
        let (left, right) = self.column();
        let height = |part: &Part| self.part_height(context, part, right - left);
        let Some(row) = spec.card.iter().position(|part| matches!(part, Part::Row { check: own, .. } if *own == check)) else {
            return;
        };
        let under = spec.card[row + 1..].iter().take_while(|part| matches!(part, Part::Check { under_logo: true, .. }));
        // Nothing follows the card on a page whose rows open.
        let card_top = self.content_height - COLUMN_PADDING - self.card_height(context, &spec.card, right - left);
        let top = card_top + spec.card[..row].iter().map(height).sum::<f32>();
        let bottom = top + height(&spec.card[row]) + under.map(height).sum::<f32>();
        let whole = bottom + 16.0 - self.body.height();
        self.scroll = self.scroll.max(whole).min(top - 16.0).max(0.0);
    }

    /// The ring around the focus, while the keyboard moved it last.
    pub(super) fn draw_focus(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let Some(focus) = self.focus.filter(|_| self.focus_visible) else {
            return Ok(());
        };
        let Some(bounds) = self.box_of(focus) else {
            return Ok(());
        };
        let radius = match focus {
            Target::Check(_) => 3.0,
            Target::TryAgainSpace => 4.0,
            _ => 6.0,
        };
        if focus.in_body() {
            let body = self.body;
            context.with_clip(body, |context| draw_focus_ring(context, palette, self.style, bounds, radius))
        } else {
            draw_focus_ring(context, palette, self.style, bounds, radius)
        }
    }

    /// Where `target` was drawn; the language switch as its whole track.
    pub(super) fn box_of(&self, target: Target) -> Option<LogicalRect> {
        if let Target::Language(_) = target {
            let options: Vec<LogicalRect> = self
                .hits
                .iter()
                .filter(|(_, hit)| matches!(hit, Target::Language(_)))
                .map(|(bounds, _)| *bounds)
                .collect();
            let first = options.first()?;
            let last = options.last()?;
            return Some(LogicalRect { left: first.left - 2.0, top: first.top - 2.0, right: last.right + 2.0, bottom: last.bottom + 2.0 });
        }
        self.hits.iter().find(|(_, hit)| *hit == target).map(|(bounds, _)| *bounds)
    }
}
