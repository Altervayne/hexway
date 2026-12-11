//! The timeline as drawn: the ruler with its ticks and labels, the bar the
//! whole recording lies on, the stretches the cuts took out as hatched gaps
//! in the outline role, the selected range (`range_draw`), the text spans
//! as chips stacked on one lane and the hide spans on a second, each with a
//! glyph for its kind (the later over the earlier, the selected in
//! front, its end handles shown only while the video is paused), the
//! range's handles and Cut pill over them, and the playhead: a 2 DIP accent
//! line under a hexagon cap.

// -- Crate Imports --
use super::dock_input::ChipEnd;
use super::range_draw::draw_range;
use super::readout::ruler_text;
use super::timeline::{ChipBox, ChipKind, Timeline, gaps};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle};
use crate::screen_tools::Document;
use crate::ui::controls::control_plate;
use crate::ui::snap_editor::EditorView;
use crate::ui::snap_editor::draw::rule_ink;
use crate::ui::snap_editor::target::EditorTarget;

/// How far a ruler label sits right of its tick, and the room it keeps from
/// the window's edge.
pub(super) const LABEL_LEAD: f32 = 3.0;
/// A major tick's height and a minor one's, above the ruler's foot.
const MAJOR_TICK: f32 = 7.0;
const MINOR_TICK: f32 = 4.0;
/// The distance between the hatch's strokes along the bar, which is 5 DIPs
/// across the strokes.
const HATCH_PITCH: f32 = 7.07;
/// The playhead's cap, and where its line starts under the timeline's top.
const CAP_WIDTH: f32 = 10.0;
const CAP_HEIGHT: f32 = 9.0;
const LINE_START: f32 = 8.0;
/// A chip's radius, and its end handles' width and the room round its text.
const CHIP_RADIUS: f32 = 4.0;
const HANDLE_WIDTH: f32 = 8.0;
const HANDLE_REACH: f32 = 3.0;
const TEXT_INSET: f32 = 4.0;
const HANDLED_INSET: f32 = 8.0;
/// The grip's size inside a handle.
const GRIP: (f32, f32) = (2.0, 6.0);
/// A hide chip's glyph: its side, the cells of a mosaic's checker along it and
/// the room it keeps from the chip's ends.
const GLYPH_SIDE: f32 = 6.0;
const GLYPH_CELLS: f32 = 3.0;
const GLYPH_ROOM: f32 = 3.0;

impl EditorView {
    /// Draw the timeline in `area` over `document`'s kept ranges and spans.
    pub(in crate::ui::snap_editor) fn draw_timeline(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        area: LogicalRect,
        document: &Document,
    ) -> Result<(), RenderError> {
        let (Some(kept), Some(video)) = (document.kept(), self.video.clone()) else {
            return Ok(());
        };
        let timeline = Timeline::new(area, kept.duration_ms());
        if let Some(own) = self.video.as_mut() {
            own.timeline = area;
        }
        self.hits.push((area, EditorTarget::Timeline));
        draw_ruler(context, palette, &timeline, area.right + 16.0)?;
        let bar = timeline.bar();
        self.hits.push((bar, EditorTarget::Bar));
        let track = control_plate(style, bar, CHIP_RADIUS);
        context.fill_shape(&track, Fill::Solid(palette.surface_pressed))?;
        context.outline_shape(&track, rule_ink(palette, style))?;
        for gap in gaps(kept) {
            draw_gap(context, palette, timeline.span_rect(gap, bar))?;
        }
        let band = video.band();
        let points = if video.pulling() { (None, None) } else { (video.cut_in, video.cut_out) };
        draw_range(context, (palette, catalog), &timeline, (points, band))?;
        for chip in timeline.chips(document, &self.selection, video.chip_preview()) {
            let handled = chip.selected && !video.playing;
            draw_chip(context, (palette, style), &chip, handled)?;
            self.hits.push((chip.bounds, EditorTarget::Chip(chip.id)));
            if handled {
                let [start, end] = handle_rects(chip.bounds);
                self.hits.push((start, EditorTarget::ChipEnd(chip.id, ChipEnd::Start)));
                self.hits.push((end, EditorTarget::ChipEnd(chip.id, ChipEnd::End)));
            }
        }
        if let Some(band) = band.filter(|band| !band.pulled) {
            let handles = timeline.range_handles((band.from, band.to));
            for (handle, end) in handles.into_iter().zip([ChipEnd::Start, ChipEnd::End]) {
                draw_handle(context, (palette, style), handle)?;
                self.hits.push((handle, EditorTarget::RangeEnd(end)));
            }
        }
        draw_playhead(context, palette, &timeline, video.playhead_ms)?;
        self.draw_cut_pill(context, (palette, style, catalog), &timeline, band.filter(|band| !band.pulled))
    }
}

/// The ruler's ticks along its foot, and a label after each major one that
/// fits before `limit`.
fn draw_ruler(context: &mut RenderContext<'_>, palette: &Palette, timeline: &Timeline, limit: f32) -> Result<(), RenderError> {
    let ruler = timeline.ruler();
    let scale = context.dpi_scale();
    for tick in timeline.ruler_ticks() {
        let height = if tick.major { MAJOR_TICK } else { MINOR_TICK };
        let x = scale.snap(tick.x);
        context.fill_rect(LogicalRect { left: x, right: x + scale.device_pixel(), top: ruler.bottom - height, bottom: ruler.bottom }, palette.stroke_strong)?;
        if !tick.major {
            continue;
        }
        let label = ruler_text(tick.ms);
        let width = context.measure_text(&label, TextStyle::Caption).width.ceil();
        if x + LABEL_LEAD + width <= limit {
            let place = LogicalRect { left: x + LABEL_LEAD, right: x + LABEL_LEAD + width, ..ruler };
            context.draw_text(&label, TextStyle::Caption, place, palette.text_tertiary, TextAlignment::Leading)?;
        }
    }
    Ok(())
}

/// A gap the cuts left: the base ground, hatched with the outline role's
/// strokes slanting up to the right, under a strong edge.
fn draw_gap(context: &mut RenderContext<'_>, palette: &Palette, gap: LogicalRect) -> Result<(), RenderError> {
    context.fill_rect(gap, palette.surface_base)?;
    let pixel = context.dpi_scale().device_pixel();
    let (reach, height) = (gap.width() + gap.height(), gap.height());
    context.with_clip(gap, |context| {
        let mut offset = 0.0;
        while offset < reach {
            let from = LogicalPoint { x: gap.left + offset - height, y: gap.bottom };
            let to = LogicalPoint { x: gap.left + offset, y: gap.top };
            context.draw_line(from, to, pixel, palette.stroke_strong)?;
            offset += HATCH_PITCH;
        }
        Ok(())
    })?;
    context.outline_shape(&Shape::Rect(gap), palette.stroke_strong)
}

/// Where a selected chip's two end handles sit: each sticks out of its end
/// by `HANDLE_REACH`.
fn handle_rects(chip: LogicalRect) -> [LogicalRect; 2] {
    [chip.left - HANDLE_REACH, chip.right + HANDLE_REACH - HANDLE_WIDTH].map(|left| LogicalRect { left, right: left + HANDLE_WIDTH, ..chip })
}

/// A chip's fill, outline and text ink: the accent wash selected; at rest a
/// text chip on the control surface and a hide on its own tint, in the
/// primary text the tint is made to carry.
pub(super) fn chip_colours(palette: &Palette, chip: &ChipBox) -> (Color, Color, Color) {
    match (chip.selected, chip.kind) {
        (true, _) => (palette.accent_wash_strong, palette.accent, palette.text_primary),
        (false, ChipKind::Text) => (palette.surface_control, palette.stroke_strong, palette.text_secondary),
        (false, _) => (palette.hide_tint, palette.stroke_strong, palette.text_primary),
    }
}

/// A chip on the lane: its plate, its text clipped to it and, when
/// `handled`, the two handles on its ends.
fn draw_chip(context: &mut RenderContext<'_>, (palette, style): (&Palette, BarStyle), chip: &ChipBox, handled: bool) -> Result<(), RenderError> {
    let plate = control_plate(style, chip.bounds, CHIP_RADIUS);
    let (fill, outline, ink) = chip_colours(palette, chip);
    context.fill_shape(&plate, Fill::Solid(fill))?;
    context.outline_shape(&plate, outline)?;
    if chip.kind != ChipKind::Text {
        draw_glyph(context, chip, palette.text_primary)?;
    }
    let inset = if handled { HANDLED_INSET } else { TEXT_INSET };
    let text = LogicalRect { left: chip.bounds.left + inset, right: chip.bounds.right - inset, ..chip.bounds };
    if text.width() > 0.0 && !chip.text.is_empty() {
        context.with_clip(chip.bounds, |context| context.draw_text(&chip.text, TextStyle::Caption, text, ink, TextAlignment::Leading))?;
    }
    if !handled {
        return Ok(());
    }
    for handle in handle_rects(chip.bounds) {
        draw_handle(context, (palette, style), handle)?;
    }
    Ok(())
}

/// A hide chip's type glyph in the middle of its plate when the plate is wide
/// enough to hold it: a filled square for a solid, a checker of squares for a
/// mosaic.
fn draw_glyph(context: &mut RenderContext<'_>, chip: &ChipBox, ink: Color) -> Result<(), RenderError> {
    let bounds = chip.bounds;
    if bounds.width() < GLYPH_SIDE + 2.0 * GLYPH_ROOM {
        return Ok(());
    }
    let (left, top) = ((bounds.left + bounds.right - GLYPH_SIDE) / 2.0, (bounds.top + bounds.bottom - GLYPH_SIDE) / 2.0);
    let cell = if chip.kind == ChipKind::Mosaic { GLYPH_SIDE / GLYPH_CELLS } else { GLYPH_SIDE };
    let cells = if chip.kind == ChipKind::Mosaic { GLYPH_CELLS as u32 } else { 1 };
    for row in 0..cells {
        for column in (0..cells).filter(|column| (row + column) % 2 == 0) {
            let (x, y) = (left + column as f32 * cell, top + row as f32 * cell);
            context.fill_rect(LogicalRect { left: x, top: y, right: x + cell, bottom: y + cell }, ink)?;
        }
    }
    Ok(())
}

/// A grab handle in `handle`: an accent plate with a grip in its middle.
pub(super) fn draw_handle(context: &mut RenderContext<'_>, (palette, style): (&Palette, BarStyle), handle: LogicalRect) -> Result<(), RenderError> {
    context.fill_shape(&control_plate(style, handle, CHIP_RADIUS), Fill::Solid(palette.accent))?;
    let (x, y) = ((handle.left + handle.right) / 2.0, (handle.top + handle.bottom) / 2.0);
    let grip = LogicalRect { left: x - GRIP.0 / 2.0, right: x + GRIP.0 / 2.0, top: y - GRIP.1 / 2.0, bottom: y + GRIP.1 / 2.0 };
    context.fill_rect(grip, palette.on_accent)
}

/// The playhead at `ms`: a line the timeline's height under a hexagon cap.
fn draw_playhead(context: &mut RenderContext<'_>, palette: &Palette, timeline: &Timeline, ms: u64) -> Result<(), RenderError> {
    let scale = context.dpi_scale();
    let area = timeline.area;
    let x = scale.snap(timeline.x_of(ms));
    let line = LogicalRect { left: x - 1.0, right: x + 1.0, top: area.top + LINE_START, bottom: area.bottom };
    context.fill_rect(line, palette.accent)?;
    let cap = LogicalRect { left: x - CAP_WIDTH / 2.0, right: x + CAP_WIDTH / 2.0, top: area.top, bottom: area.top + CAP_HEIGHT };
    context.fill_shape(&Shape::Hexagon { bounds: cap, point_depth: CAP_WIDTH * 0.25, axis: ShapeAxis::Horizontal }, Fill::Solid(palette.accent))
}
