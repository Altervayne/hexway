//! A row that shows a value at its end, as text: About's version row,
//! "Hexway 1.0.0", so the person can compare it with the download page.

// -- Crate Imports --
use super::SettingsView;
use super::clipboard_meter::clipboard_words;
use super::copy;
use super::model::SettingsModel;
use super::rows::RowId;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};

/// The value's line height.
pub(in crate::ui) const VALUE_HEIGHT: f32 = 20.0;

/// The value row `id` shows.
pub(in crate::ui) fn row_value(id: RowId, model: &SettingsModel, catalog: &Catalog) -> String {
    match id {
        RowId::Version => catalog.fill(copy::VERSION_VALUE, [&model.version]),
        RowId::ClipboardImages => clipboard_words(model, catalog),
        _ => String::new(),
    }
}

impl SettingsView {
    /// Draw row `id`'s value at the end of `bounds`.
    pub(in crate::ui) fn draw_row_value(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        id: RowId,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        if id == RowId::ClipboardImages {
            return self.draw_clipboard_space(context, palette, bounds);
        }
        let value = row_value(id, &self.model, self.catalog);
        context.draw_text(&value, TextStyle::Body, bounds, palette.text_secondary, TextAlignment::Trailing)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::row_value;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::ui::settings::SettingsView;
    use crate::ui::settings::outcome::SettingsAction;
    use crate::ui::settings::target::Target;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::row_rule::reason;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::test_model;

    #[test]
    fn about_names_the_version_and_uninstalls_only_the_installed_copy() {
        let mut model = test_model::model();
        model.version = "1.0.0".to_owned();
        assert_eq!(row_value(RowId::Version, &model, Catalog::english()), "Hexway 1.0.0");
        let waits = reason(&model, Page::About, 0, RowId::Uninstall).expect("a copy Setup did not install waits");
        assert!(waits.holds && waits.link.is_none());
        assert_eq!(Catalog::english().text(waits.text), "This copy was not installed by Setup.");
        model.installed = true;
        assert_eq!(reason(&model, Page::About, 0, RowId::Uninstall), None);
        let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::english());
        let opened = view.activate(Target::Button(RowId::Uninstall), std::time::Instant::now());
        assert_eq!(opened.action, SettingsAction::OpenUninstaller, "it opens the uninstaller and nothing else");
    }
}
