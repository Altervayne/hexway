//! Drawing one row of the History panel: its plate (hovered, pressed, with a
//! ring after a key), the well with the thumbnail or the kind's glyph, the
//! play badge and length of a recording, the two lines of text, and the
//! actions of a hovered or focused row. A file's state is a mark and words,
//! never a colour alone; a row that says "Copied" shows no actions.

// -- Crate Imports --
use super::layout::{self, rect};
use super::rows::{DetailInk, DetailMark, HistoryRow, RowAct, RowThumb, Well};
use super::{HistoryPanel, Target, shifted};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::{PressLook, centred_box, control_plate, draw_focus_ring, draw_press_plate};
use crate::ui::copy::{HISTORY_COPIED, HISTORY_NOT_COPIED};
use crate::ui::glyphs::glyph_edit::{CHECK, FOLDER, LETTERS};
use crate::ui::glyphs::glyph_instruments::{RULER, VIDEO};
use crate::ui::glyphs::glyph_tools::{CLIPBOARD, DUPLICATE};
use crate::ui::glyphs::place_glyphs::PICTURES;
use crate::ui::glyphs::shell_glyphs::BALLOON_WARNING;
use crate::ui::glyphs::status_glyphs::PLAY;

/// A swatch darker than this, in the sum of its channels, gets an outline.
const DARK_SWATCH: u32 = 120;
/// The alpha of the plate under a badge and a length.
const BADGE_ALPHA: f32 = 0.86;
/// A mark ahead of a second line, and the room after it.
const MARK: f32 = 12.0;
const MARK_GAP: f32 = 4.0;

impl HistoryPanel {
    pub(super) fn draw_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        origin: LogicalPoint,
        slot: usize,
    ) -> Result<(), RenderError> {
        let index = self.first_row + slot;
        let Some(row) = self.feed.rows.get(index) else {
            return Ok(());
        };
        let (hot, copied) = (self.hot(index), self.copy_state(index));
        let plate = shifted(layout::plate(slot), origin);
        let look = PressLook { hovered: hot, pressed: self.pressed == Some(Target::Row(index)), disabled: false };
        draw_press_plate(context, palette, self.style, plate, look)?;
        if self.ring && !self.link_focus && self.focus == Some(index) {
            draw_focus_ring(context, palette, self.style, plate, 6.0)?;
        }
        self.draw_well(context, palette, row, shifted(layout::well(slot), origin))?;
        let actions = if hot && copied.is_none() { row.actions.len() } else { 0 };
        let (first, second) = layout::lines(slot, layout::text_right(actions));
        let (first, second) = (shifted(first, origin), shifted(second, origin));
        let title = self.titles.get(index).map_or(row.title.as_str(), |(resting, busy)| if hot { busy } else { resting });
        let ink = if row.dimmed { palette.text_tertiary } else { palette.text_primary };
        context.draw_text(title, TextStyle::BodyStrong, first, ink, TextAlignment::Leading)?;
        self.draw_detail(context, palette, row, second, copied)?;
        for (position, action) in row.actions.iter().enumerate().filter(|_| actions > 0) {
            let bounds = shifted(layout::action(slot, position, actions), origin);
            let target = Target::Action(index, position);
            let (hovered, pressed) = (self.hovered == Some(target), self.pressed == Some(target));
            let lit = action.enabled && (hovered || pressed);
            if lit {
                context.fill_shape(&control_plate(self.style, bounds, 6.0), Fill::Solid(palette.surface_pressed))?;
            }
            let ink = match (action.enabled, lit) {
                (false, _) => palette.text_disabled,
                (true, true) => palette.text_primary,
                (true, false) => palette.text_secondary,
            };
            self.draw_action(context, palette, action.act, bounds, ink)?;
        }
        Ok(())
    }

    /// The row's second line: its mark and words, or how its copy went
    /// (`copied` says whether it failed).
    fn draw_detail(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &HistoryRow,
        line: LogicalRect,
        copied: Option<bool>,
    ) -> Result<(), RenderError> {
        let (mark, mark_ink, text, ink) = if let Some(failed) = copied {
            if failed {
                (Some(&BALLOON_WARNING), palette.status_critical, self.catalog.text(HISTORY_NOT_COPIED), palette.status_critical)
            } else {
                (Some(&CHECK), palette.accent, self.catalog.text(HISTORY_COPIED), palette.text_primary)
            }
        } else {
            let ink = match row.detail.ink {
                DetailInk::Secondary => palette.text_secondary,
                DetailInk::Tertiary => palette.text_tertiary,
                DetailInk::Critical => palette.status_critical,
            };
            let (glyph, mark_ink) = match row.detail.mark {
                Some(DetailMark::Warning) => (Some(&BALLOON_WARNING), ink),
                Some(DetailMark::Clipboard) => (Some(&CLIPBOARD), palette.text_tertiary),
                None => (None, ink),
            };
            (glyph, mark_ink, row.detail.text.as_str(), ink)
        };
        let mut text_box = line;
        if let Some(glyph) = mark {
            let place = LogicalRect {
                left: line.left,
                top: line.top + (line.height() - MARK) / 2.0,
                right: line.left + MARK,
                bottom: line.top + (line.height() + MARK) / 2.0,
            };
            context.stroke_glyph(glyph, place, mark_ink, self.finish())?;
            text_box.left += MARK + MARK_GAP;
        }
        context.draw_text(text, TextStyle::Caption, text_box, ink, TextAlignment::Leading)
    }

    /// One hover action's icon: a glyph of 16, or the favourite's hexagon.
    fn draw_action(&self, context: &mut RenderContext<'_>, palette: &Palette, act: RowAct, bounds: LogicalRect, ink: Color) -> Result<(), RenderError> {
        let glyph = match act {
            RowAct::Copy | RowAct::CopyFile | RowAct::CopyImage => &DUPLICATE,
            RowAct::ShowInFolder => &FOLDER,
            RowAct::Open => return Ok(()),
            RowAct::Star { on } => {
                let mark = Shape::Hexagon { bounds: centred_rect(bounds, 12.0, 10.0), point_depth: 3.0, axis: ShapeAxis::Horizontal };
                if on {
                    return context.fill_shape(&mark, Fill::Solid(palette.accent));
                }
                return context.stroke_shape(&mark, 1.0, ink);
            }
        };
        context.stroke_glyph(glyph, centred_box(bounds, 16.0), ink, self.finish())
    }

    /// The well: its frame, then the thumbnail, or the kind's glyph while
    /// there is none, with a recording's badge and length.
    fn draw_well(&self, context: &mut RenderContext<'_>, palette: &Palette, row: &HistoryRow, well: LogicalRect) -> Result<(), RenderError> {
        let radius = 4.0;
        context.fill_shape(&control_plate(self.style, well, radius), Fill::Solid(palette.surface_control))?;
        context.outline_shape(&control_plate(self.style, well, radius), palette.stroke_subtle)?;
        let pixel = context.dpi_scale().device_pixel();
        let inner = LogicalRect { left: well.left + pixel, top: well.top + pixel, right: well.right - pixel, bottom: well.bottom - pixel };
        let picture = matches!(row.well, Well::Picture | Well::Video);
        let loading = match row.thumb {
            RowThumb::Loading => true,
            RowThumb::Image(key) => !context.image_failed(key),
            RowThumb::None => false,
        };
        let drawn = match row.thumb {
            RowThumb::Image(key) if picture => context.draw_image(key, inner, 1.0)?,
            _ => false,
        };
        let ink = palette.text_tertiary;
        match row.well {
            Well::Picture if !drawn => context.stroke_glyph(&PICTURES, centred_box(inner, 20.0), ink, self.finish())?,
            Well::Video if !drawn => context.stroke_glyph(&VIDEO, centred_box(inner, 20.0), ink, self.finish())?,
            Well::Letters => context.stroke_glyph(&LETTERS, centred_box(inner, 24.0), palette.text_secondary, self.finish())?,
            Well::Ruler => context.stroke_glyph(&RULER, centred_box(inner, 24.0), palette.text_secondary, self.finish())?,
            Well::Colour(red, green, blue) => {
                let swatch = Shape::Hexagon { bounds: centred_rect(inner, 40.0, 35.0), point_depth: 10.0, axis: ShapeAxis::Horizontal };
                context.fill_shape(&swatch, Fill::Solid(Color::from_rgb8(red, green, blue)))?;
                if u32::from(red) + u32::from(green) + u32::from(blue) < DARK_SWATCH {
                    context.outline_shape(&swatch, palette.stroke_strong)?;
                }
            }
            _ => {}
        }
        if row.well == Well::Video && (drawn || !loading) {
            self.draw_badge(context, palette, inner)?;
            if let Some(length) = row.length.as_ref().filter(|_| drawn) {
                self.draw_length(context, palette, inner, length)?;
            }
        }
        Ok(())
    }

    /// The play badge, a hexagon with a triangle, at the well's bottom left.
    fn draw_badge(&self, context: &mut RenderContext<'_>, palette: &Palette, inner: LogicalRect) -> Result<(), RenderError> {
        let badge = rect(inner.left + 2.0, inner.bottom - 2.0 - 18.0, 20.0, 18.0);
        let shape = Shape::Hexagon { bounds: badge, point_depth: 5.0, axis: ShapeAxis::Horizontal };
        context.fill_shape(&shape, Fill::Solid(palette.surface_base.with_alpha(BADGE_ALPHA)))?;
        context.fill_glyph(&PLAY, centred_box(badge, 12.0), palette.text_primary)
    }

    /// A recording's length, in a chip at the well's bottom right.
    fn draw_length(&self, context: &mut RenderContext<'_>, palette: &Palette, inner: LogicalRect, length: &str) -> Result<(), RenderError> {
        let width = context.measure_text(length, TextStyle::Label).width + 6.0;
        let chip = rect(inner.right - 2.0 - width, inner.bottom - 2.0 - 14.0, width, 14.0);
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: chip, radius: 2.0 },
            BarStyle::Console => Shape::Rect(chip),
        };
        context.fill_shape(&shape, Fill::Solid(palette.surface_base.with_alpha(BADGE_ALPHA)))?;
        context.draw_text(length, TextStyle::Label, chip, palette.text_primary, TextAlignment::Center)
    }
}

/// A box of `width` by `height` centred in `bounds`.
fn centred_rect(bounds: LogicalRect, width: f32, height: f32) -> LogicalRect {
    let (x, y) = ((bounds.left + bounds.right) / 2.0, (bounds.top + bounds.bottom) / 2.0);
    LogicalRect { left: x - width / 2.0, top: y - height / 2.0, right: x + width / 2.0, bottom: y + height / 2.0 }
}
