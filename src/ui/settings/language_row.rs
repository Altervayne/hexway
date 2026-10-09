//! The Language row: Windows' choice first, with the language it gives after
//! it, then each language Hexway has, each named in its own language so a
//! person who chose the wrong one can read the way back. One line per choice,
//! so the list grows by lines however long the names run. The pseudo-locale
//! is never offered.

// -- Crate Imports --
use super::SettingsView;
use super::control_size::LINE_ROW;
use super::copy;
use super::model::SettingsModel;
use super::rows::RowId;
use super::target::Target;
use crate::config::{Edit, LanguageSetting};
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::draw_focus_ring;
use crate::ui::copy::Phrase;

/// The settings each line of the row writes, in order.
fn choices() -> Vec<LanguageSetting> {
    std::iter::once(LanguageSetting::Auto)
        .chain(offered_languages().map(|tag| LanguageSetting::Tag(tag.to_owned())))
        .collect()
}

/// The line the settings choose, if one does: a regional tag chooses its
/// language's line ("fr-ca" chooses French), a tag no line offers chooses
/// none.
pub(in crate::ui) fn chosen_language(model: &SettingsModel) -> Option<usize> {
    let chosen = &model.settings.language;
    choices()
        .iter()
        .position(|choice| match (choice.tag(), chosen.tag()) {
            (None, None) => true,
            (Some(line), Some(tag)) => tag == line || tag.starts_with(&format!("{line}-")),
            _ => false,
        })
}

/// The language a line names: Windows', or a language in its own words.
fn choice_name(choice: &LanguageSetting, catalog: &Catalog) -> String {
    match choice.tag() {
        None => catalog.text(copy::LANGUAGE_FOLLOW_WINDOWS).to_owned(),
        Some(tag) => Catalog::bundled(tag).map_or(tag, Catalog::name).to_owned(),
    }
}

/// The edit choosing line `index` makes, and its step.
pub(in crate::ui) fn language_edit(
    model: &SettingsModel,
    index: usize,
    catalog: &Catalog,
) -> Option<(Vec<Edit>, Phrase)> {
    if chosen_language(model) == Some(index) {
        return None;
    }
    let choice = choices().into_iter().nth(index)?;
    // Windows' line is catalog text, kept as its key so the step reads in the
    // language shown later; a language's own name is the same in every one.
    let label = Phrase::new(copy::STEP_CHOICE).with_copy("setting", copy::LANGUAGE.step?);
    let label = match choice.tag() {
        None => label.with_copy("choice", copy::LANGUAGE_FOLLOW_WINDOWS),
        Some(_) => label.with("choice", choice_name(&choice, catalog)),
    };
    Some((vec![Edit::Language(choice)], label))
}

impl SettingsView {
    /// Draw in `catalog`'s language from the next frame. A search runs again
    /// in it, a refusal under a row, said in the old language, goes, and the
    /// Language row stays where it shows, under the pointer that chose.
    pub fn set_catalog(&mut self, catalog: &'static Catalog) {
        if std::ptr::eq(catalog, self.catalog) {
            return;
        }
        self.anchor = self
            .layout
            .row(RowId::Language)
            .map(|row| (RowId::Language, row.bounds.top - self.scroll));
        self.catalog = catalog;
        self.note = None;
        self.swap = None;
        self.search_hits = super::search::search_rows(self.search.text(), catalog);
    }

    /// The Language row's lines in `bounds`, each with its mark.
    pub(in crate::ui) fn draw_languages(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let chosen = chosen_language(&self.model);
        for (index, choice) in choices().iter().enumerate() {
            let top = bounds.top + index as f32 * LINE_ROW;
            let line = LogicalRect {
                top,
                bottom: top + LINE_ROW,
                ..bounds
            };
            let target = Target::Segment(RowId::Language, index);
            let hovered = self.hover == Some(target);
            if hovered && !disabled {
                context.fill_shape(&self.plate(line, 6.0), Fill::Solid(palette.plate_hover))?;
            }
            let center = (line.top + line.bottom) / 2.0;
            let ring = LogicalRect {
                left: line.left + 8.0,
                top: center - 8.0,
                right: line.left + 24.0,
                bottom: center + 8.0,
            };
            let on = chosen == Some(index);
            let ink = if disabled {
                palette.text_disabled
            } else if on {
                palette.accent
            } else {
                palette.text_secondary
            };
            let circle = |bounds: LogicalRect| Shape::RoundedRect {
                bounds,
                radius: bounds.width() / 2.0,
            };
            context.outline_shape(&circle(ring), ink)?;
            if on {
                let dot = LogicalRect {
                    left: ring.left + 4.0,
                    top: ring.top + 4.0,
                    right: ring.right - 4.0,
                    bottom: ring.bottom - 4.0,
                };
                context.fill_shape(&circle(dot), Fill::Solid(ink))?;
            }
            let name = choice_name(choice, self.catalog);
            let text_ink = if disabled {
                palette.text_disabled
            } else {
                palette.text_primary
            };
            let label = LogicalRect {
                left: ring.right + 12.0,
                ..line
            };
            context.draw_text(
                &name,
                TextStyle::Body,
                label,
                text_ink,
                TextAlignment::Leading,
            )?;
            if choice.tag().is_none() {
                let width = context.measure_text(&name, TextStyle::Body).width.ceil();
                let after = LogicalRect {
                    left: label.left + width + 8.0,
                    ..label
                };
                context.draw_text(
                    &self.model.windows_language,
                    TextStyle::Body,
                    after,
                    palette.text_tertiary,
                    TextAlignment::Leading,
                )?;
            }
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, line, 6.0)?;
            }
            if !disabled {
                self.hits.push((line, target));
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
    use super::{chosen_language, language_edit};
    use crate::config::{BarStyle, Edit, LanguageSetting};
    use crate::locale::Catalog;
    use crate::ui::copy::Phrase;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::test_model::model;
    use crate::ui::settings::{SETTINGS_MINIMUM_SIZE, SettingsView};

    fn french() -> &'static Catalog {
        Catalog::bundled("fr").expect("bundled")
    }

    #[test]
    fn a_line_makes_its_edit_and_a_step_that_reads_in_the_language_shown_later() {
        let mut chosen_french = model();
        chosen_french.settings.language = LanguageSetting::Tag("fr".to_owned());
        let (edits, label) = language_edit(&chosen_french, 0, french()).expect("an edit");
        assert_eq!(edits, [Edit::Language(LanguageSetting::Auto)]);
        // Chosen while French showed, read after the swap to English.
        assert_eq!(
            label.render(Catalog::english()),
            "Language to Follow Windows"
        );
        let (edits, _) = language_edit(&model(), 2, Catalog::english()).expect("an edit");
        assert_eq!(
            edits,
            [Edit::Language(LanguageSetting::Tag("fr".to_owned()))]
        );
    }

    #[test]
    fn a_regional_tag_chooses_its_language_line() {
        let mut canadian = model();
        canadian.settings.language = LanguageSetting::Tag("fr-ca".to_owned());
        assert_eq!(chosen_language(&canadian), Some(2));
        canadian.settings.language = LanguageSetting::Tag("de".to_owned());
        assert_eq!(chosen_language(&canadian), None);
        assert_eq!(chosen_language(&model()), Some(0));
    }

    #[test]
    fn a_swap_keeps_the_language_row_where_it_showed_and_a_refresh_keeps_a_note() {
        let measure = |text: &str, _| text.chars().count() as f32 * 7.0;
        let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
        view.set_size(SETTINGS_MINIMUM_SIZE);
        view.page = Page::About;
        view.relayout_with(&measure);
        view.scroll = view.scroll_limit().min(24.0);
        let top = |view: &SettingsView| {
            view.layout
                .row(RowId::Language)
                .expect("the row")
                .bounds
                .top
                - view.scroll
        };
        let before = top(&view);
        view.set_catalog(french());
        view.relayout_with(&measure);
        assert_eq!(top(&view), before);
        view.note = Some((RowId::Language, Phrase::verbatim("note")));
        view.set_catalog(french());
        assert!(view.note.is_some(), "the same language changes nothing");
    }
}
