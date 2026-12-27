//! Drawing one row: the rule between it and the row above, a door's plate,
//! its label and the info button after it, its help line (after a note
//! naming the screens that keep their own value, with its action to the
//! Screens page), the lock's line with "Open" when `config.ini` sets it or
//! the reason it waits, dimmed, a refusal under it in the critical colour,
//! the reset glyph when its value differs from the default, and its
//! control.

// -- Crate Imports --
use super::SettingsView;
use super::content_draw::shifted;
use super::copy;
use super::layout::RowLayout;
use super::row_layout::{HELP_GAP, NOTE_INSET, NOTE_LINE, keeps_note_room};
use super::rows::Control;
use super::sheet::{INFO_GAP, SheetOwner, info_cell};
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::glyphs::{glyph_edit, glyph_set};

impl SettingsView {
    /// Draw `row`, moved down by `by`.
    pub(in crate::ui) fn draw_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        by: f32,
    ) -> Result<(), RenderError> {
        if self.draw_subhead(context, palette, row, by)? {
            return Ok(());
        }
        if row.spec.control == Control::Ring {
            return self.draw_ring_card(context, palette, row, shifted(row.bounds, by));
        }
        let bounds = shifted(row.bounds, by);
        let scale = context.dpi_scale();
        if row.separated {
            let rule = LogicalRect {
                left: bounds.left + 16.0,
                top: scale.snap(bounds.top),
                right: bounds.right - 16.0,
                bottom: scale.snap(bounds.top) + scale.device_pixel(),
            };
            context.fill_rect(rule, palette.stroke_subtle)?;
        }
        self.draw_door(context, palette, row, bounds)?;
        let label_box = shifted(row.label_box, by);
        let waits = row.text.waits.filter(|_| !row.text.locked());
        let label_ink = match waits {
            Some(waits) if waits.holds => palette.text_tertiary,
            _ => palette.text_primary,
        };
        let info = row.spec.detail.map(|_| {
            info_cell(label_box, context.measure_text(&row.text.label, TextStyle::Body).width)
        });
        let label_room = match info {
            Some(cell) => LogicalRect { right: cell.left - INFO_GAP, ..label_box },
            None => label_box,
        };
        if !self.draw_member_field(context, palette, row.spec.id, label_box)? {
            context.draw_text(&row.text.label, TextStyle::Body, label_room, label_ink, TextAlignment::Leading)?;
        }
        if let Some(cell) = info {
            self.draw_info(context, palette, cell, SheetOwner::Row(row.spec.id))?;
        }
        self.draw_state_badge(context, palette, row, label_box)?;
        let mut line_top = label_box.bottom + HELP_GAP;
        let locked = row.text.locked();
        for (index, line) in row.help_lines.iter().enumerate() {
            let mut line_box = LogicalRect {
                top: line_top,
                bottom: line_top + 16.0,
                ..label_box
            };
            if locked && index == 0 {
                let glyph = LogicalRect {
                    left: line_box.left,
                    top: line_top,
                    right: line_box.left + 16.0,
                    bottom: line_top + 16.0,
                };
                context.stroke_glyph(
                    &glyph_set::LOCK,
                    glyph,
                    palette.text_secondary,
                    self.finish(),
                )?;
                line_box.left += 20.0;
            } else if let Some(waits) = waits.filter(|_| index == 0) {
                self.draw_wait_mark(context, palette, line_box, waits)?;
                line_box.left += 20.0;
            }
            let failed = self.draw_failed_check(context, palette, (row, index == 0), line_box)?;
            line_box.left += failed.unwrap_or(0.0);
            context.draw_text(
                line,
                TextStyle::Caption,
                line_box,
                if failed.is_some() { palette.status_critical } else { palette.text_secondary },
                TextAlignment::Leading,
            )?;
            if index + 1 == row.lead_lines {
                let width = context.measure_text(line, TextStyle::Caption).width.ceil();
                let action = LogicalRect {
                    left: line_box.left + width + 8.0,
                    top: line_top - 2.0,
                    right: line_box.left + width + 8.0,
                    bottom: line_top + 18.0,
                };
                self.draw_text_action(
                    context,
                    palette,
                    action,
                    self.catalog.text(copy::PAGE_SCREENS),
                    Target::GoToScreens(row.spec.id),
                )?;
            }
            let last = index + 1 == row.help_lines.len();
            if let Some(page) = waits.and_then(|waits| waits.link).filter(|_| last) {
                self.draw_reason_link(context, palette, (line_box, line), (row.spec.id, page))?;
            }
            if locked && last {
                let width = context.measure_text(line, TextStyle::Caption).width.ceil();
                let open = LogicalRect {
                    left: line_box.left + width + 8.0,
                    top: line_top - 2.0,
                    right: line_box.left + width + 8.0 + 40.0,
                    bottom: line_top + 18.0,
                };
                self.draw_text_action(
                    context,
                    palette,
                    open,
                    self.catalog.text(copy::OPEN),
                    Target::LockOpen(row.spec.id),
                )?;
            }
            line_top += 16.0;
        }
        line_top = self.draw_state_lines(context, palette, row, (label_box, line_top))?;
        if let Some(note) = row.note_lines.last() {
            let glyph = LogicalRect {
                left: label_box.left,
                top: line_top + 4.0,
                right: label_box.left + 12.0,
                bottom: line_top + 16.0,
            };
            context.stroke_glyph(
                &glyph_edit::CLOSE,
                glyph,
                palette.status_critical,
                GlyphFinish::Round,
            )?;
            let mut note_box = LogicalRect {
                left: label_box.left + NOTE_INSET,
                top: line_top + 2.0,
                right: label_box.right,
                bottom: line_top + 18.0,
            };
            for line in &row.note_lines {
                context.draw_text(line, TextStyle::Caption, note_box, palette.status_critical, TextAlignment::Leading)?;
                note_box.top += NOTE_LINE;
                note_box.bottom += NOTE_LINE;
            }
            // A colour field's remedy takes the line under its note; any
            // other follows the note on its line.
            let (after, action_top) = if keeps_note_room(row.spec) {
                (note_box.left, note_box.top - 2.0)
            } else {
                let width = context.measure_text(note, TextStyle::Caption).width.ceil();
                (note_box.left + width + 8.0, note_box.top - 2.0 - NOTE_LINE)
            };
            let action_line = LogicalRect {
                top: action_top,
                bottom: action_top + NOTE_LINE,
                ..note_box
            };
            self.draw_remedy(context, palette, (row.spec.id, after), action_line)?;
            if let Some((swap_row, _)) = self.swap {
                if swap_row == row.spec.id {
                    let width = context.measure_text(note, TextStyle::Caption).width.ceil();
                    let action = LogicalRect {
                        left: note_box.left + width + 8.0,
                        top: note_box.top - 2.0 - NOTE_LINE,
                        right: note_box.left + width + 8.0,
                        bottom: note_box.bottom + 2.0 - NOTE_LINE,
                    };
                    self.draw_text_action(
                        context,
                        palette,
                        action,
                        self.catalog.text(copy::USE_IT_HERE),
                        Target::HotkeySwap(row.spec.id),
                    )?;
                }
            }
        }
        if let Some(reset) = row.reset {
            let reset = shifted(reset, by);
            let target = Target::Reset(row.spec.id);
            let hovered = self.hover == Some(target);
            if hovered {
                context.fill_shape(
                    &self.plate(reset, 6.0),
                    Fill::Solid(palette.surface_control),
                )?;
            }
            let glyph = LogicalRect {
                left: reset.left + 5.0,
                top: reset.top + 5.0,
                right: reset.right - 5.0,
                bottom: reset.bottom - 5.0,
            };
            let ink = if hovered {
                palette.text_primary
            } else {
                palette.text_tertiary
            };
            context.stroke_glyph(&glyph_set::RESTART, glyph, ink, self.finish())?;
            if self.shows_focus(target) {
                crate::ui::controls::draw_focus_ring(context, palette, self.style, reset, 6.0)?;
            }
            self.hits.push((reset, target));
        }
        self.draw_row_control(context, palette, row, shifted(row.control, by))
    }

    /// A small text action: words on a plate that shows under the pointer.
    pub(in crate::ui) fn draw_text_action(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        text: &str,
        target: Target,
    ) -> Result<(), RenderError> {
        let width = context.measure_text(text, TextStyle::Caption).width.ceil() + 12.0;
        let bounds = LogicalRect {
            right: bounds.left + width,
            ..bounds
        };
        let hovered = self.hover == Some(target) || self.pressed == Some(target);
        let fill = if hovered {
            palette.plate_hover
        } else {
            palette.surface_control
        };
        context.fill_shape(&self.plate(bounds, 4.0), Fill::Solid(fill))?;
        context.draw_text(
            text,
            TextStyle::Caption,
            bounds,
            palette.text_primary,
            TextAlignment::Center,
        )?;
        if self.shows_focus(target) {
            crate::ui::controls::draw_focus_ring(context, palette, self.style, bounds, 4.0)?;
        }
        self.hits.push((bounds, target));
        Ok(())
    }
}
