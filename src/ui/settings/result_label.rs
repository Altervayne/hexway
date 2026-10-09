//! A search result's label: the run the search matched in bold, then where
//! the setting lives, quieter.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::fill;

impl SettingsView {
    /// A result's label with the matched run in bold, then its path.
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
        let runs = [
            (&label[..start], TextStyle::Body, palette.text_primary),
            (
                &label[start..end],
                TextStyle::BodyStrong,
                palette.text_primary,
            ),
            (&label[end..], TextStyle::Body, palette.text_primary),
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
        let path = fill(copy::RESULT_AFTER_LABEL, &[("path", path)]);
        let rest = LogicalRect { left, ..bounds };
        context.draw_text(
            &path,
            TextStyle::Body,
            rest,
            palette.text_tertiary,
            TextAlignment::Leading,
        )
    }
}
