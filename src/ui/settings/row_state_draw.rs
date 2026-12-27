//! Drawing what a row says about where it leads and why it waits: a door
//! row's plate under the pointer or the focus, with its chevron, the whole
//! row answering; the hollow hexagon a reason starts with (a lock means
//! `config.ini` holds a row, a hexagon that a state does) and the link that
//! ends it; and the line a waiting group's card opens with.

// -- Crate Imports --
use super::SettingsView;
use super::layout::{CONDITION_TEXT_LEFT, RowLayout};
use super::pages::Page;
use super::modules_page::draw_missing_mark;
use super::row_rule::{Reason, Waits};
use super::rows::{Control, RowId};
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::draw_focus_ring;
use crate::ui::glyphs::glyph_edit;

impl SettingsView {
    /// A door row's plate, chevron and target, before its words; `false` for
    /// a row that is not a door.
    pub(in crate::ui) fn draw_door(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<bool, RenderError> {
        if !matches!(row.spec.control, Control::Door(_)) {
            return Ok(false);
        }
        let target = Target::Button(row.spec.id);
        let plate = LogicalRect {
            left: bounds.left + 4.0,
            top: bounds.top + 4.0,
            right: bounds.right - 4.0,
            bottom: bounds.bottom - 4.0,
        };
        let focused = self.shows_focus(target);
        if self.hover == Some(target) || self.pressed == Some(target) || focused {
            context.fill_shape(&self.plate(plate, 6.0), Fill::Solid(palette.surface_control))?;
        }
        if focused {
            draw_focus_ring(context, palette, self.style, plate, 6.0)?;
        }
        let center = (bounds.top + bounds.bottom) / 2.0;
        let chevron = LogicalRect {
            left: bounds.right - 28.0,
            top: center - 6.0,
            right: bounds.right - 16.0,
            bottom: center + 6.0,
        };
        context.stroke_glyph(&glyph_edit::CHEVRON_RIGHT, chevron, palette.text_secondary, self.finish())?;
        self.hits.push((bounds, target));
        Ok(true)
    }

    /// The hollow hexagon at the start of a reason's line `line`.
    pub(in crate::ui) fn draw_reason_mark(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        line: LogicalRect,
    ) -> Result<(), RenderError> {
        let center = (line.top + line.bottom) / 2.0;
        let hexagon = Shape::Hexagon {
            bounds: LogicalRect {
                left: line.left + 1.0,
                top: center - 6.0,
                right: line.left + 11.0,
                bottom: center + 6.0,
            },
            point_depth: 3.0,
            axis: ShapeAxis::Vertical,
        };
        context.outline_shape(&hexagon, palette.text_tertiary)
    }

    /// The mark of a row that waits: the dashed one while what it needs is a
    /// module not added.
    pub(in crate::ui) fn draw_wait_mark(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        line: LogicalRect,
        waits: Waits,
    ) -> Result<(), RenderError> {
        match waits.link.and_then(|page| self.model.modules.missing(page)) {
            Some(_) => draw_missing_mark(context, LogicalRect { right: line.left + 16.0, ..line }, palette.text_secondary),
            None => self.draw_reason_mark(context, palette, line),
        }
    }

    /// The link to `page` that ends a reason, after its last line's words
    /// `words` in `line`.
    pub(in crate::ui) fn draw_reason_link(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (line, words): (LogicalRect, &str),
        (row, page): (RowId, Page),
    ) -> Result<(), RenderError> {
        let width = context.measure_text(words, TextStyle::Caption).width.ceil();
        let action = LogicalRect {
            left: line.left + width + 8.0,
            top: line.top - 2.0,
            right: line.left + width + 8.0,
            bottom: line.top + 18.0,
        };
        let name = self.catalog.text(self.model.modules.link_name(page));
        self.draw_text_action(context, palette, action, name, Target::Link(row, page))
    }

    /// The line a waiting group's card opens with: its hexagon, its words
    /// `lines`, its link at the right, and a rule under it.
    pub(in crate::ui) fn draw_condition(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (bounds, lines): (LogicalRect, &[String]),
        (row, reason): (RowId, Reason),
    ) -> Result<(), RenderError> {
        let words_top = ((bounds.top + bounds.bottom) / 2.0 - lines.len() as f32 * 8.0).round();
        let mark = LogicalRect {
            left: bounds.left + 16.0,
            top: words_top,
            right: bounds.left + 28.0,
            bottom: words_top + 16.0,
        };
        self.draw_reason_mark(context, palette, mark)?;
        if let Some(page) = reason.link {
            let name = self.catalog.text(page.name());
            let width = context.measure_text(name, TextStyle::Caption).width.ceil() + 12.0;
            let center = (bounds.top + bounds.bottom) / 2.0;
            let action = LogicalRect {
                left: bounds.right - 12.0 - width,
                top: center - 10.0,
                right: bounds.right - 12.0,
                bottom: center + 10.0,
            };
            self.draw_text_action(context, palette, action, name, Target::Link(row, page))?;
        }
        for (index, line) in lines.iter().enumerate() {
            let top = words_top + index as f32 * 16.0;
            let words = LogicalRect {
                left: bounds.left + CONDITION_TEXT_LEFT,
                top,
                right: bounds.right - 12.0,
                bottom: top + 16.0,
            };
            context.draw_text(line, TextStyle::Caption, words, palette.text_secondary, TextAlignment::Leading)?;
        }
        let scale = context.dpi_scale();
        let rule = LogicalRect {
            left: bounds.left + 16.0,
            top: scale.snap(bounds.bottom) - scale.device_pixel(),
            right: bounds.right - 16.0,
            bottom: scale.snap(bounds.bottom),
        };
        context.fill_rect(rule, palette.stroke_subtle)
    }
}
