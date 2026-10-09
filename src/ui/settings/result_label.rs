//! A search result's label: the run the search matched in bold, and where
//! the setting lives, quieter, in the order the language puts them.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};

impl SettingsView {
    /// A result's label with the matched run in bold, and its path.
    pub(in crate::ui) fn draw_matched_label(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        label: &str,
        matched: Option<(usize, usize)>,
        path: &str,
    ) -> Result<(), RenderError> {
        let (start, end) = matched.unwrap_or((0, 0));
        let whole = self.catalog.fill(copy::RESULT_LABEL, [label, path]);
        let at = whole.find(label).unwrap_or(0);
        let label_end = at + label.len();
        let runs = [
            (&whole[..at], TextStyle::Body, palette.text_tertiary),
            (
                &whole[at..at + start],
                TextStyle::Body,
                palette.text_primary,
            ),
            (
                &whole[at + start..at + end],
                TextStyle::BodyStrong,
                palette.text_primary,
            ),
            (
                &whole[at + end..label_end],
                TextStyle::Body,
                palette.text_primary,
            ),
            (&whole[label_end..], TextStyle::Body, palette.text_tertiary),
        ];
        let mut left = bounds.left;
        for (text, style, ink) in runs {
            if text.is_empty() {
                continue;
            }
            let width = context.measure_text(text, style).width;
            let run = LogicalRect { left, ..bounds };
            context.draw_text(text, style, run, ink, TextAlignment::Leading)?;
            left += width;
        }
        Ok(())
    }
}
