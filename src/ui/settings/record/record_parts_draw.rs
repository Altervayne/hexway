//! The editor window's own parts of its content: the recessed well an open
//! step's fields sit in, and the small headings of their groups in it.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::content_draw::shifted;
use super::super::editor::EditorRow;
use super::super::layout::RowLayout;
use super::super::rows::RowId;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};

impl SettingsView {
    /// The well in `bounds`: the window's base, inside a hairline.
    pub(in crate::ui) fn draw_well(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let shape = self.plate(bounds, 6.0);
        context.fill_shape(&shape, Fill::Solid(palette.surface_base))?;
        context.outline_shape(&shape, palette.stroke_subtle)
    }

    /// A small heading in the well, under a rule when a row comes before
    /// it; `false` for any other row.
    pub(in crate::ui) fn draw_subhead(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        by: f32,
    ) -> Result<bool, RenderError> {
        if !matches!(row.spec.id, RowId::Editor(EditorRow::WhatItDoes(_) | EditorRow::ItsWindow(_))) {
            return Ok(false);
        }
        let bounds = shifted(row.bounds, by);
        if row.separated {
            let scale = context.dpi_scale();
            let rule = LogicalRect {
                top: scale.snap(bounds.top),
                bottom: scale.snap(bounds.top) + scale.device_pixel(),
                ..bounds
            };
            context.fill_rect(rule, palette.stroke_subtle)?;
        }
        let words = shifted(row.label_box, by);
        let text = match self.style {
            crate::config::BarStyle::Console => row.text.label.to_uppercase(),
            crate::config::BarStyle::Premium => row.text.label.clone(),
        };
        context.draw_text(&text, TextStyle::CaptionStrong, words, palette.text_secondary, TextAlignment::Leading)?;
        Ok(true)
    }
}
