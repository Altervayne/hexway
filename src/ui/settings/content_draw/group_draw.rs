//! A group's heading: its module's logo when it is a module's group, its
//! name, tracked and in capitals on console, the info button after it when
//! the group has a sheet, then a hairline to the column's edge.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::ModuleLogo;
use crate::ui::copy::console_upper;
use crate::ui::glyphs::draw_module_logo;
use crate::ui::settings::SettingsView;
use crate::ui::settings::sheet::{SheetOwner, info_cell};

/// A module's logo before a group's name, and the gap after it.
const LOGO_SIDE: f32 = 20.0;
const LOGO_GAP: f32 = 8.0;

impl SettingsView {
    /// Draw the heading `title` in `bounds`, with the logo and the info
    /// button for the sheet `sheet` opens.
    pub(in crate::ui) fn draw_group(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (bounds, title): (LogicalRect, &str),
        (sheet, logo): (Option<SheetOwner>, Option<ModuleLogo>),
    ) -> Result<(), RenderError> {
        let text = match self.style {
            BarStyle::Premium => title.to_owned(),
            BarStyle::Console => console_upper(title),
        };
        let center = context.dpi_scale().snap((bounds.top + bounds.bottom) / 2.0);
        let mut name = bounds;
        if let Some(logo) = logo {
            let mark = LogicalRect {
                left: bounds.left,
                top: center - LOGO_SIDE / 2.0,
                right: bounds.left + LOGO_SIDE,
                bottom: center + LOGO_SIDE / 2.0,
            };
            draw_module_logo(context, mark, logo, &palette.logo, 1.0)?;
            name.left += LOGO_SIDE + LOGO_GAP;
        }
        let width = context.measure_text(&text, TextStyle::Label).width;
        context.draw_text(&text, TextStyle::Label, name, palette.text_secondary, TextAlignment::Leading)?;
        let mut end = name.left + width.ceil();
        if let Some(owner) = sheet {
            let cell = info_cell(name, width);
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
