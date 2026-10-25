//! Drawing the Tray page's icons: each by its tooltip's first line with the
//! move that puts it on the bar or among the hidden icons, or a line saying
//! Hexway holds none; beside the Windows taskbar the row says why instead.
//! One of Windows' own icons Hexway shows its own of goes by its fixed name
//! with a caption under it: off, it offers both places; brought back, the
//! other place and its default; brought back while Windows shows none, only
//! its default.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy::{TRAY_ABSENT, TRAY_DEFAULT, TRAY_IN_USE_ONLY, TRAY_OWN_INSTEAD, TRAY_OWN_TOO};
use super::super::rows::RowId;
use super::super::taskbar_page::replaces;
use super::draw::line_target;
use super::{TrayLine, WindowsTrayLine};
use crate::locale::TextKey;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::{TRAY_MOVE_HIDDEN, TRAY_NO_ICONS, TRAY_SHOW_ON_BAR};

/// A line's actions, by their place in the line: on the bar, among the
/// hidden icons, back to its default place.
pub(super) const TO_BAR: usize = 0;
pub(super) const TO_HIDDEN: usize = 1;
pub(super) const TO_DEFAULT: usize = 2;

/// What a line shows: the caption under its name, and its buttons, each by
/// its words and its action.
pub(super) fn tray_line_parts(line: &TrayLine) -> (Option<TextKey>, Vec<(TextKey, usize)>) {
    let other_place = if line.on_bar { (TRAY_MOVE_HIDDEN, TO_HIDDEN) } else { (TRAY_SHOW_ON_BAR, TO_BAR) };
    match line.windows {
        None => (None, vec![other_place]),
        Some(WindowsTrayLine::Off) => (Some(TRAY_OWN_INSTEAD), vec![(TRAY_SHOW_ON_BAR, TO_BAR), (TRAY_MOVE_HIDDEN, TO_HIDDEN)]),
        Some(WindowsTrayLine::BroughtBack) => (Some(TRAY_OWN_TOO), vec![other_place, (TRAY_DEFAULT, TO_DEFAULT)]),
        Some(WindowsTrayLine::Absent { in_use_only }) => {
            (Some(if in_use_only { TRAY_IN_USE_ONLY } else { TRAY_ABSENT }), vec![(TRAY_DEFAULT, TO_DEFAULT)])
        }
    }
}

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
            let (caption, actions) = tray_line_parts(icon);
            let buttons: Vec<(&str, _, bool)> =
                actions.iter().map(|(words, action)| (catalog.text(*words), line_target(RowId::TrayIcons, index, *action), disabled)).collect();
            let words_right = self.draw_line_buttons(context, palette, line, &buttons)?;
            let name = LogicalRect { right: words_right, ..line };
            match caption {
                Some(caption) => self.draw_named_line(context, palette, name, (&icon.name, catalog.text(caption), false))?,
                None => context.draw_text(&icon.name, TextStyle::Body, name, palette.text_primary, TextAlignment::Leading)?,
            }
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::copy::{TRAY_ABSENT, TRAY_DEFAULT, TRAY_IN_USE_ONLY, TRAY_OWN_INSTEAD, TRAY_OWN_TOO};
    use super::super::{TrayLine, WindowsTrayLine};
    use super::{TO_BAR, TO_DEFAULT, TO_HIDDEN, tray_line_parts};
    use crate::ui::copy::{TRAY_MOVE_HIDDEN, TRAY_SHOW_ON_BAR};

    fn line(on_bar: bool, windows: Option<WindowsTrayLine>) -> TrayLine {
        TrayLine { id: 1, name: "Volume (Windows)".to_owned(), on_bar, windows }
    }

    #[test]
    fn an_app_s_icon_offers_the_other_place_alone() {
        assert_eq!(tray_line_parts(&line(true, None)), (None, vec![(TRAY_MOVE_HIDDEN, TO_HIDDEN)]));
        assert_eq!(tray_line_parts(&line(false, None)), (None, vec![(TRAY_SHOW_ON_BAR, TO_BAR)]));
    }

    #[test]
    fn windows_own_icon_says_where_it_stands_and_offers_its_default_once_brought_back() {
        let off = tray_line_parts(&line(false, Some(WindowsTrayLine::Off)));
        assert_eq!(off, (Some(TRAY_OWN_INSTEAD), vec![(TRAY_SHOW_ON_BAR, TO_BAR), (TRAY_MOVE_HIDDEN, TO_HIDDEN)]));
        let on_bar = tray_line_parts(&line(true, Some(WindowsTrayLine::BroughtBack)));
        assert_eq!(on_bar, (Some(TRAY_OWN_TOO), vec![(TRAY_MOVE_HIDDEN, TO_HIDDEN), (TRAY_DEFAULT, TO_DEFAULT)]));
        let hidden = tray_line_parts(&line(false, Some(WindowsTrayLine::BroughtBack)));
        assert_eq!(hidden, (Some(TRAY_OWN_TOO), vec![(TRAY_SHOW_ON_BAR, TO_BAR), (TRAY_DEFAULT, TO_DEFAULT)]));
        let in_use = tray_line_parts(&line(false, Some(WindowsTrayLine::Absent { in_use_only: true })));
        assert_eq!(in_use, (Some(TRAY_IN_USE_ONLY), vec![(TRAY_DEFAULT, TO_DEFAULT)]));
        let absent = tray_line_parts(&line(true, Some(WindowsTrayLine::Absent { in_use_only: false })));
        assert_eq!(absent, (Some(TRAY_ABSENT), vec![(TRAY_DEFAULT, TO_DEFAULT)]), "no move while Windows shows none");
    }
}
