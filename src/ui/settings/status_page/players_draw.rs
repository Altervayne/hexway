//! Drawing the players kept off the bar: each by its name with "Show on the
//! bar again", or a line saying none is hidden.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::rows::RowId;
use super::draw::line_target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};

impl SettingsView {
    pub(super) fn draw_hidden_players(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let hidden = self.model.settings.media.hidden_apps.clone();
        if hidden.is_empty() {
            let line = Self::line_at(bounds, 0);
            let none = catalog.text(copy::NO_HIDDEN_PLAYERS);
            return context.draw_text(none, TextStyle::Body, line, palette.text_tertiary, TextAlignment::Leading);
        }
        for (index, app) in hidden.iter().enumerate() {
            let line = Self::line_at(bounds, index);
            let name = self.model.calendar.player_names.get(index).cloned().unwrap_or_else(|| app.clone());
            let buttons = [(catalog.text(copy::SHOW_PLAYER_AGAIN), line_target(RowId::HiddenPlayers, index, 0), disabled)];
            let words_right = self.draw_line_buttons(context, palette, line, &buttons)?;
            let words = LogicalRect {
                right: words_right,
                ..line
            };
            context.draw_text(&name, TextStyle::Body, words, palette.text_primary, TextAlignment::Leading)?;
        }
        Ok(())
    }
}
