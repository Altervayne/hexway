//! The Clipboard-only images row's value: a meter of the space the history's
//! clipboard-only images take against its caps, with the sizes in words
//! under it, right-aligned; a quiet placeholder stands until the history has
//! been read.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::{ClipboardSpace, SettingsModel};
use super::rows::RowId;
use crate::config::module_history::{PAYLOAD_BYTES_CAP, PAYLOAD_COUNT_CAP};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::file_size_words;

/// The meter's track.
const METER_WIDTH: f32 = 180.0;
const METER_HEIGHT: f32 = 6.0;
const METER_RADIUS: f32 = 3.0;
/// Between the meter and the words under it, and the words' line.
const METER_GAP: f32 = 4.0;
const WORDS_HEIGHT: f32 = 18.0;

/// The words the row shows: the space used against the caps, or the
/// placeholder while the history has not been read.
pub(in crate::ui) fn clipboard_words(model: &SettingsModel, catalog: &Catalog) -> String {
    match model.screen_tools.snap.clipboard_space {
        None => catalog.text(copy::CLIPBOARD_IMAGES_WAITING).to_owned(),
        Some(space) => {
            let (used, cap) = (file_size_words(space.bytes, catalog), file_size_words(PAYLOAD_BYTES_CAP, catalog));
            catalog.count(copy::CLIPBOARD_IMAGES_USED, space.images, [&used, &cap])
        }
    }
}

/// How full the meter is, 0 to 1: whichever cap, the bytes or the images, is
/// nearer.
pub(in crate::ui) fn clipboard_fill(space: ClipboardSpace) -> f32 {
    let bytes = space.bytes as f64 / PAYLOAD_BYTES_CAP as f64;
    let images = space.images as f64 / PAYLOAD_COUNT_CAP as f64;
    bytes.max(images).clamp(0.0, 1.0) as f32
}

/// The style of the value row `id` shows.
pub(in crate::ui) fn value_style(id: RowId) -> TextStyle {
    if id == RowId::ClipboardImages { TextStyle::Caption } else { TextStyle::Body }
}

/// The room of the value row `id`, given the width of its words.
pub(in crate::ui) fn clipboard_size(id: RowId, words: f32, line: f32) -> (f32, f32) {
    if id == RowId::ClipboardImages {
        (words.max(METER_WIDTH), METER_HEIGHT + METER_GAP + WORDS_HEIGHT)
    } else {
        (words, line)
    }
}

impl SettingsView {
    /// Draw the meter and its words at the end of `bounds`.
    pub(in crate::ui) fn draw_clipboard_space(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let track = LogicalRect {
            left: bounds.right - METER_WIDTH,
            right: bounds.right,
            bottom: bounds.top + METER_HEIGHT,
            ..bounds
        };
        context.fill_shape(&self.plate(track, METER_RADIUS), Fill::Solid(palette.meter_track))?;
        if let Some(space) = self.model.screen_tools.snap.clipboard_space {
            let width = (METER_WIDTH * clipboard_fill(space)).round();
            if width >= 1.0 {
                let filled = LogicalRect { right: track.left + width, ..track };
                context.fill_shape(&self.plate(filled, METER_RADIUS.min(width / 2.0)), Fill::Solid(palette.meter_fill))?;
            }
        }
        let line = LogicalRect { top: track.bottom + METER_GAP, ..bounds };
        let words = clipboard_words(&self.model, self.catalog);
        context.draw_text(&words, TextStyle::Caption, line, palette.text_secondary, TextAlignment::Trailing)
    }
}
