//! Drawing a form's own fields: the name field with its accent frame, its
//! text shown selected until the first key and then followed by the caret,
//! and a window to tick, with its icon and title, or the reason it cannot be
//! ticked, dimmed.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_edit::CHECK;

impl WindowFlyout {
    /// A window to tick, the row at `index`, in its box.
    pub(super) fn draw_check_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let FlyoutRow::Check {
            icon,
            initial,
            title,
            ticked,
            reason,
            ..
        } = &self.rows[index]
        else {
            return Ok(());
        };
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let enabled = reason.is_none();
        let alpha = if enabled { 1.0 } else { 0.4 };
        let tick = LogicalRect {
            left: bounds.left + 12.0,
            top: middle - 8.0,
            right: bounds.left + 28.0,
            bottom: middle + 8.0,
        };
        let plate = self.plate(tick, 4.0);
        if *ticked && enabled {
            context.fill_shape(&plate, Fill::Solid(palette.accent))?;
            let glyph = LogicalRect {
                left: tick.left + 3.0,
                top: tick.top + 3.0,
                right: tick.right - 3.0,
                bottom: tick.bottom - 3.0,
            };
            context.stroke_glyph(&CHECK, glyph, palette.on_accent, self.finish())?;
        } else {
            context.outline_shape(&plate, palette.stroke_strong.with_alpha(alpha))?;
        }
        let icon_row = LogicalRect {
            left: tick.right,
            ..bounds
        };
        self.draw_icon(context, palette, &[icon.as_ref()], *initial, icon_row, 16.0)?;
        let mut right = bounds.right - 8.0;
        if let Some(reason) = reason {
            let width = context
                .measure_text(reason, TextStyle::Caption)
                .width
                .ceil();
            let reason_box = LogicalRect {
                left: (right - width).max(tick.right + 40.0),
                right,
                ..bounds
            };
            context.draw_text(
                reason,
                TextStyle::Caption,
                reason_box,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
            right = reason_box.left - 8.0;
        }
        let title_box = LogicalRect {
            left: tick.right + 8.0 + 16.0 + 8.0,
            right: right.max(tick.right + 32.0),
            ..bounds
        };
        let ink = if enabled {
            palette.text_primary
        } else {
            palette.text_disabled
        };
        context.draw_text(
            title,
            TextStyle::Caption,
            title_box,
            ink,
            TextAlignment::Leading,
        )?;
        Ok(())
    }

    /// The name field: a control-coloured box with an accent frame, its text
    /// shown selected until the first key, else followed by the caret.
    pub(super) fn draw_name_field(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        text: &str,
        fresh: bool,
    ) -> Result<(), RenderError> {
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let field = LogicalRect {
            left: bounds.left + 4.0,
            top: middle - 16.0,
            right: bounds.right - 4.0,
            bottom: middle + 16.0,
        };
        let plate = self.plate(field, 6.0);
        context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
        context.outline_shape(&plate, palette.accent)?;
        let text_box = LogicalRect {
            left: field.left + 10.0,
            right: field.right - 10.0,
            ..field
        };
        let width = context.measure_text(text, TextStyle::Body).width.ceil();
        if fresh && !text.is_empty() {
            let selection = LogicalRect {
                left: text_box.left - 1.0,
                top: middle - 10.0,
                right: (text_box.left + width + 1.0).min(text_box.right),
                bottom: middle + 10.0,
            };
            context.fill_rect(selection, palette.text_selection)?;
        }
        context.draw_text(
            text,
            TextStyle::Body,
            text_box,
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        if !fresh {
            let pixel = context.dpi_scale().device_pixel();
            let caret_left = (text_box.left + width + 1.0).min(text_box.right);
            let caret = LogicalRect {
                left: caret_left,
                top: middle - 9.0,
                right: caret_left + pixel.max(1.0),
                bottom: middle + 9.0,
            };
            context.fill_rect(caret, palette.text_primary)?;
        }
        Ok(())
    }
}
