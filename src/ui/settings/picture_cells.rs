//! Choices shown as pictures beside each other, as a settings row lays them
//! out and draws them: each picture with its name and what it does under it,
//! the chosen one ringed in the accent. Where a row's width is too narrow for
//! their words they stand in fewer columns.

// -- Crate Imports --
use super::SettingsView;
use super::target::Target;
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::wrap;

/// A picture's height, and its plate's corners.
pub(super) const PICTURE_HEIGHT: f32 = 92.0;
const RADIUS: f32 = 6.0;
const GAP: f32 = 12.0;
/// From the words of one row of pictures to the rings of the next.
const ROW_GAP: f32 = 12.0;
/// The rings stand this far out of a picture, over the card's padding.
const RING: f32 = 4.0;
const NAME_GAP: f32 = 10.0;
const NAME_LINE: f32 = 20.0;
const WORDS_LINE: f32 = 16.0;
/// The most lines of words under a picture while all stand in one row.
const MOST_LINES: usize = 3;

/// How the pictures stand in one width.
pub(super) struct PictureCells {
    pub(super) columns: usize,
    pub(super) cell_width: f32,
    /// What each does, wrapped to its cell.
    pub(super) words: Vec<Vec<String>>,
}

impl PictureCells {
    /// All in one row while every name and its words fit there, else in
    /// `fewer` columns.
    pub(super) fn of(
        width: f32,
        (names, words, fewer): (&[TextKey], &[TextKey], usize),
        measure: &dyn Fn(&str, TextStyle) -> f32,
        catalog: &Catalog,
    ) -> PictureCells {
        let one = PictureCells::in_columns(names.len(), width, words, measure, catalog);
        let named = names.iter().all(|name| measure(catalog.text(*name), TextStyle::Body).ceil() <= one.cell_width);
        if named && one.words.iter().all(|lines| lines.len() <= MOST_LINES) {
            return one;
        }
        PictureCells::in_columns(fewer, width, words, measure, catalog)
    }

    fn in_columns(columns: usize, width: f32, words: &[TextKey], measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> PictureCells {
        let cell_width = ((width - GAP * (columns - 1) as f32) / columns as f32).floor();
        let caption = |text: &str| measure(text, TextStyle::Caption);
        let words = words.iter().map(|key| wrap(&caption, catalog.text(*key), cell_width.max(40.0))).collect();
        PictureCells { columns, cell_width, words }
    }

    /// The height of each row of pictures, as its longest words make it.
    fn row_heights(&self) -> impl Iterator<Item = f32> + '_ {
        self.words.chunks(self.columns).map(|row| {
            let lines = row.iter().map(Vec::len).max().unwrap_or(0);
            RING + PICTURE_HEIGHT + NAME_GAP + NAME_LINE + lines as f32 * WORDS_LINE
        })
    }

    pub(super) fn height(&self) -> f32 {
        self.row_heights().map(|height| height + ROW_GAP).sum::<f32>() - ROW_GAP
    }

    /// The cell of the picture at `index`, the first standing at `left` and
    /// `top`.
    pub(super) fn cell(&self, index: usize, left: f32, top: f32) -> LogicalRect {
        let (row, column) = (index / self.columns, index % self.columns);
        let left = left + column as f32 * (self.cell_width + GAP);
        let top = top + self.row_heights().take(row).map(|height| height + ROW_GAP).sum::<f32>();
        let height = self.row_heights().nth(row).unwrap_or(0.0);
        LogicalRect { left, top, right: left + self.cell_width, bottom: top + height }
    }
}

/// One picture's cell as it draws.
pub(super) struct PictureCell<'a> {
    pub(super) bounds: LogicalRect,
    pub(super) target: Target,
    pub(super) name: TextKey,
    pub(super) words: &'a [String],
    pub(super) chosen: bool,
    pub(super) disabled: bool,
}

impl SettingsView {
    /// Draw `cell`, `picture` drawing what is in its view, and record where
    /// it answers.
    pub(super) fn draw_picture_cell(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        cell: PictureCell<'_>,
        picture: impl FnOnce(&mut RenderContext<'_>, LogicalRect) -> Result<(), RenderError>,
    ) -> Result<(), RenderError> {
        let PictureCell { bounds, target, name, words, chosen, disabled } = cell;
        let (left, top) = (bounds.left, bounds.top + RING);
        let view = LogicalRect { left, top, right: bounds.right, bottom: top + PICTURE_HEIGHT };
        picture(context, view)?;
        if disabled {
            let veil = palette.surface_raised.with_alpha(0.6);
            context.fill_shape(&self.plate(view, RADIUS), Fill::Solid(veil))?;
        }
        let ring = match (self.shows_focus(target), chosen) {
            (true, _) => Some(palette.text_primary),
            (false, true) if disabled => Some(palette.text_disabled),
            (false, true) => Some(palette.accent),
            (false, false) => None,
        };
        match ring {
            Some(color) => {
                let around = |by: f32| LogicalRect {
                    left: view.left - by,
                    top: view.top - by,
                    right: view.right + by,
                    bottom: view.bottom + by,
                };
                context.stroke_shape(&self.plate(around(1.0), RADIUS + 1.0), 2.0, palette.surface_raised)?;
                context.stroke_shape(&self.plate(around(3.0), RADIUS + 3.0), 2.0, color)?;
            }
            None => {
                let hot = !disabled && self.hover == Some(target);
                let edge = if hot { palette.text_secondary } else { palette.stroke_strong };
                context.outline_shape(&self.plate(view, RADIUS), edge)?;
            }
        }
        let line = |top: f32, height: f32| LogicalRect { left, top, right: bounds.right, bottom: top + height };
        let ink = |live| if disabled { palette.text_disabled } else { live };
        let first = view.bottom + NAME_GAP;
        context.draw_text(self.catalog.text(name), TextStyle::Body, line(first, NAME_LINE), ink(palette.text_primary), TextAlignment::Leading)?;
        for (row, words) in words.iter().enumerate() {
            let below = line(first + NAME_LINE + row as f32 * WORDS_LINE, WORDS_LINE);
            context.draw_text(words, TextStyle::Caption, below, ink(palette.text_secondary), TextAlignment::Leading)?;
        }
        if !disabled {
            self.hits.push((bounds, target));
        }
        Ok(())
    }
}
