//! Choices shown as pictures beside each other, as a settings row lays them
//! out and draws them: each picture with its name and what it does under it,
//! the chosen one ringed in the accent. Where a row's width is too narrow for
//! their words they stand in fewer columns. A small one, a picture key, has
//! its name alone, in the smaller type.

// -- Crate Imports --
use super::SettingsView;
use super::pictures::Picture;
use super::rows::RowId;
use super::target::Target;
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::wrap;

/// A picture's height, and its plate's corners.
pub(super) const PICTURE_HEIGHT: f32 = 92.0;
const RADIUS: f32 = 6.0;
const GAP: f32 = 12.0;
/// The narrowest a picture may be where more columns would fit.
const NARROWEST: f32 = 100.0;
/// From the words of one row of pictures to the rings of the next.
const ROW_GAP: f32 = 12.0;
/// The rings stand this far out of a picture, over the card's padding.
pub(super) const RING: f32 = 4.0;
const NAME_GAP: f32 = 10.0;
const NAME_LINE: f32 = 20.0;
const WORDS_LINE: f32 = 16.0;
/// From a picture key to its name, and the name's line.
pub(super) const KEY_NAME_GAP: f32 = 6.0;
pub(super) const KEY_NAME_LINE: f32 = 16.0;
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

    /// Pictures with a name alone, `count` of them, in the most of `columns`
    /// that leaves room for the widest name.
    pub(super) fn named(width: f32, (count, widest): (usize, f32), columns: &[usize]) -> PictureCells {
        let cell = |columns: usize| ((width - GAP * (columns - 1) as f32) / columns as f32).floor();
        let fits = |columns: &&usize| cell(**columns) >= widest.ceil().max(NARROWEST);
        let columns = columns.iter().find(fits).or(columns.last()).copied().unwrap_or(1);
        PictureCells { columns, cell_width: cell(columns), words: vec![Vec::new(); count] }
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
    /// The picture's own height: one lower than a full card is a key.
    pub(super) height: f32,
    /// The row, and which of its pictures this is.
    pub(super) place: (RowId, usize),
    pub(super) picture: Picture,
    pub(super) name: &'a str,
    pub(super) words: &'a [String],
    pub(super) chosen: bool,
    /// It shows it cannot be chosen.
    pub(super) disabled: bool,
    /// It answers a click.
    pub(super) answers: bool,
}

impl SettingsView {
    /// Draw `cell`, and record where it answers.
    pub(super) fn draw_picture_cell(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        cell: PictureCell<'_>,
    ) -> Result<(), RenderError> {
        let PictureCell { bounds, height, place, picture, name, words, chosen, disabled, answers } = cell;
        let target = Target::Segment(place.0, place.1);
        let (left, top) = (bounds.left, bounds.top + RING);
        let view = LogicalRect { left, top, right: bounds.right, bottom: top + height };
        let edge = if answers && self.hover == Some(target) { palette.text_secondary } else { palette.stroke_strong };
        let saves = picture == Picture::Save;
        if saves {
            self.draw_save_place(context, view, (edge, palette.text_secondary))?;
        } else {
            self.draw_kept(context, place, (view, self.plate(view, RADIUS)), &picture)?;
        }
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
            None if !saves => context.outline_shape(&self.plate(view, RADIUS), edge)?,
            None => {}
        }
        let line = |top: f32, height: f32| LogicalRect { left, top, right: bounds.right, bottom: top + height };
        let ink = |live| if disabled { palette.text_disabled } else { live };
        let (gap, high, style) = if height < PICTURE_HEIGHT {
            (KEY_NAME_GAP, KEY_NAME_LINE, TextStyle::Caption)
        } else {
            (NAME_GAP, NAME_LINE, TextStyle::Body)
        };
        let first = view.bottom + gap;
        context.draw_text(name, style, line(first, high), ink(palette.text_primary), TextAlignment::Leading)?;
        for (row, words) in words.iter().enumerate() {
            let below = line(first + high + row as f32 * WORDS_LINE, WORDS_LINE);
            context.draw_text(words, TextStyle::Caption, below, ink(palette.text_secondary), TextAlignment::Leading)?;
        }
        if answers {
            self.hits.push((bounds, target));
        }
        Ok(())
    }
}
