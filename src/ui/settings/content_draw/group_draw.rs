//! A group's heading: its name, tracked and in capitals on console, the info
//! button after it when the group has a sheet, then a hairline to the
//! column's edge.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::console_upper;
use crate::ui::settings::SettingsView;
use crate::ui::settings::sheet::{SheetOwner, info_cell};

impl SettingsView {
    /// Draw the heading `title` in `bounds`, with the info button for the
    /// sheet `sheet` opens.
    pub(in crate::ui) fn draw_group(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (bounds, title): (LogicalRect, &str),
        sheet: Option<SheetOwner>,
    ) -> Result<(), RenderError> {
        let text = match self.style {
            BarStyle::Premium => title.to_owned(),
            BarStyle::Console => console_upper(title),
        };
        let width = context.measure_text(&text, TextStyle::Label).width;
        context.draw_text(&text, TextStyle::Label, bounds, palette.text_secondary, TextAlignment::Leading)?;
        let center = context.dpi_scale().snap((bounds.top + bounds.bottom) / 2.0);
        let mut end = bounds.left + width.ceil();
        if let Some(owner) = sheet {
            let cell = info_cell(bounds, width);
            self.draw_info(context, palette, cell, owner)?;
            end = cell.right;
        }
        let rule = LogicalRect {
            left: end + 12.0,
            top: center,
            right: bounds.right,
            bottom: center + context.dpi_scale().device_pixel(),
        };
        context.fill_rect(rule, palette.stroke_subtle)
    }
}
