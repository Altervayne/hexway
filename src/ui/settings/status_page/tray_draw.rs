//! Drawing the Tray page's icons: each by its tooltip's first line with the
//! move that puts it on the bar or among the hidden icons, or a line saying
//! Hexway holds none; beside the Windows taskbar the row says why instead.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::rows::RowId;
use super::super::taskbar_page::replaces;
use super::draw::line_target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::{TRAY_MOVE_HIDDEN, TRAY_NO_ICONS, TRAY_SHOW_ON_BAR};

impl SettingsView {
    pub(super) fn draw_tray_icons(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let icons = self.model.calendar.tray.clone();
        // Beside the Windows taskbar the row's reason says why it is empty.
        if icons.is_empty() && !replaces(&self.model) {
            return Ok(());
        }
        if icons.is_empty() {
            let line = Self::line_at(bounds, 0);
            return context.draw_text(catalog.text(TRAY_NO_ICONS), TextStyle::Body, line, palette.text_tertiary, TextAlignment::Leading);
        }
        for (index, icon) in icons.iter().enumerate() {
            let line = Self::line_at(bounds, index);
            let words = catalog.text(if icon.on_bar { TRAY_MOVE_HIDDEN } else { TRAY_SHOW_ON_BAR });
            let buttons = [(words, line_target(RowId::TrayIcons, index, 0), disabled)];
            let words_right = self.draw_line_buttons(context, palette, line, &buttons)?;
            let name = LogicalRect { right: words_right, ..line };
            context.draw_text(&icon.name, TextStyle::Body, name, palette.text_primary, TextAlignment::Leading)?;
        }
        Ok(())
    }
}
