//! The picker's Glyphs tab (Hexway's glyphs, Letters, and the plate colours)
//! and its Recent tab (the pictures picked lately). The account's has no
//! plates, and its Letters come from the alias alone: with none they are off
//! and say why, never spelling the Windows name.

// -- Crate Imports --
use super::PickerHit;
use super::draw::{CELL, COLUMNS, PADDING, PANEL_WIDTH, PITCH, rect};
use super::input::PLATES;
use crate::config::{TileAppearance, TileIcon};
use crate::render::theme::{Palette, object_colour};
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_tokens::GLYPH_TOKENS;
use crate::ui::start::Start;
use crate::ui::start::account::account_words::LETTERS_NEED_NAME;
use crate::ui::start::start_menu_copy::{LETTERS, NO_PLATE, NOTHING_PICKED, PLATE};
use crate::ui::start::tile_face::{PictureFit, picture_request};

/// Cell `index` of a grid whose first cell sits at `left`, under `top`.
fn grid_cell(left: f32, top: f32, index: usize) -> LogicalRect {
    rect(
        left + (index % COLUMNS) as f32 * PITCH,
        top + 4.0 + (index / COLUMNS) as f32 * PITCH,
        CELL,
        CELL,
    )
}

/// The Letters button and the top of the row it belongs to, for a grid of
/// `count` glyphs. It flows into the last row, centred on the cells, when
/// the room after the last glyph holds it inside the grid's width; else it
/// starts a row of its own.
fn letters_place(count: usize, left: f32, top: f32) -> (LogicalRect, f32) {
    const WIDTH: f32 = 96.0;
    const HEIGHT: f32 = 28.0;
    let rows = count.div_ceil(COLUMNS);
    let used = count % COLUMNS;
    let grid_right = left + (COLUMNS - 1) as f32 * PITCH + CELL;
    let beside = left + used as f32 * PITCH;
    if used != 0 && beside + WIDTH <= grid_right {
        let row = top + 4.0 + (rows - 1) as f32 * PITCH;
        return (rect(beside, row + (CELL - HEIGHT) / 2.0, WIDTH, HEIGHT), row);
    }
    let row = top + 4.0 + rows as f32 * PITCH;
    (rect(left, row, WIDTH, HEIGHT), row)
}

/// Letters for the glyph grid, and the top of its row.
fn letters_rect(left: f32, top: f32) -> (LogicalRect, f32) {
    letters_place(GLYPH_TOKENS.len(), left, top)
}

impl Start {
    pub(super) fn draw_glyphs_tab(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        look: &TileAppearance,
        left: f32,
        top: f32,
    ) -> Result<(), RenderError> {
        let chosen = match &look.icon {
            Some(TileIcon::Glyph(token)) => Some(token.as_str()),
            _ => None,
        };
        for (index, (token, glyph)) in GLYPH_TOKENS.iter().enumerate() {
            let cell = grid_cell(left, top, index);
            self.cell(
                context,
                palette,
                cell,
                chosen == Some(*token),
                PickerHit::Glyph(index),
            )?;
            let inset = rect(cell.left + 8.0, cell.top + 8.0, 24.0, 24.0);
            context.stroke_glyph(glyph, inset, palette.text_secondary, self.finish())?;
        }
        let (letters, letters_top) = letters_rect(left, top);
        if self.picking_for_account() {
            return self.draw_account_letters(context, palette, letters, left);
        }
        self.button(
            context,
            palette,
            letters,
            self.text(LETTERS),
            PickerHit::Letters,
        )?;
        context.draw_text(
            self.text(PLATE),
            TextStyle::Label,
            rect(left, letters_top + 40.0, 120.0, 16.0),
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        let plates_top = letters_top + 60.0;
        let none = rect(left, plates_top, CELL, CELL);
        self.cell(
            context,
            palette,
            none,
            look.plate.is_none(),
            PickerHit::Plate(0),
        )?;
        context.draw_text(
            self.text(NO_PLATE),
            TextStyle::Label,
            none,
            palette.text_secondary,
            TextAlignment::Center,
        )?;
        for (index, name) in PLATES.iter().enumerate() {
            let cell = rect(left + (index + 1) as f32 * PITCH, plates_top, CELL, CELL);
            let chosen = look
                .plate
                .as_deref()
                .is_some_and(|plate| plate.eq_ignore_ascii_case(name));
            self.cell(context, palette, cell, chosen, PickerHit::Plate(index + 1))?;
            let swatch = Shape::Hexagon {
                bounds: rect(cell.left + 4.0, cell.top + 6.0, 32.0, 28.0),
                point_depth: 8.0,
                axis: ShapeAxis::Horizontal,
            };
            let colour = object_colour(name).unwrap_or(palette.surface_control);
            context.fill_shape(&swatch, Fill::Solid(colour))?;
        }
        Ok(())
    }

    /// The account's Letters: the alias's, or off with its reason.
    fn draw_account_letters(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        letters: LogicalRect,
        left: f32,
    ) ->Result<(), RenderError> {
        if self.alias_letters().is_some() {
            return self.button(context, palette, letters, self.text(LETTERS), PickerHit::Letters);
        }
        let plate = Shape::RoundedRect { bounds: letters, radius: 6.0 };
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&plate, palette.stroke_subtle)?;
        context.draw_text(self.text(LETTERS), TextStyle::Caption, letters, palette.text_disabled, TextAlignment::Center)?;
        let note = rect(letters.right + 12.0, letters.top, left + PANEL_WIDTH - PADDING * 2.0 - letters.right - 12.0, letters.height());
        let words = self.text(LETTERS_NEED_NAME);
        context.draw_text(words, TextStyle::Caption, note, palette.text_tertiary, TextAlignment::Leading)
    }

    pub(super) fn draw_recent_tab(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        top: f32,
    ) -> Result<(), RenderError> {
        if self.picker.recent.is_empty() {
            return context.draw_text(
                self.text(NOTHING_PICKED),
                TextStyle::Caption,
                rect(left, top + 4.0, 300.0, 20.0),
                palette.text_tertiary,
                TextAlignment::Leading,
            );
        }
        let scale = context.dpi_scale();
        for (index, name) in self.picker.recent.clone().iter().enumerate() {
            let cell = grid_cell(left, top, index);
            self.cell(context, palette, cell, false, PickerHit::Recent(index))?;
            let key = picture_request(name, PictureFit::Contain, (CELL, CELL), scale).key;
            context.draw_image(key, cell, 1.0)?;
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{grid_cell, letters_place, letters_rect};
    use crate::config::AppIconTarget;
    use crate::render::LogicalPoint;
    use crate::ui::glyphs::glyph_tokens::GLYPH_TOKENS;
    use crate::ui::start::picker::PickerHit;
    use crate::ui::start::start_tests::opened;
    use crate::ui::start::{Start, Target};

    /// Record the glyph cells then Letters, as the tab draws them.
    fn record(start: &mut Start) {
        let (left, top) = (16.0, 153.0);
        start.hits.clear();
        for index in 0..GLYPH_TOKENS.len() {
            start
                .hits
                .push((grid_cell(left, top, index), Target::Picker(PickerHit::Glyph(index))));
        }
        start
            .hits
            .push((letters_rect(left, top).0, Target::Picker(PickerHit::Letters)));
    }

    fn check(start: &Start) {
        let (left, top) = (16.0, 153.0);
        let (letters, _) = letters_rect(left, top);
        for index in 0..GLYPH_TOKENS.len() {
            let cell = grid_cell(left, top, index);
            let apart = cell.right <= letters.left
                || letters.right <= cell.left
                || cell.bottom <= letters.top
                || letters.bottom <= cell.top;
            assert!(apart, "Letters covers glyph {index}");
            let centre = LogicalPoint {
                x: (cell.left + cell.right) / 2.0,
                y: (cell.top + cell.bottom) / 2.0,
            };
            assert_eq!(start.hit_test(centre), Some(Target::Picker(PickerHit::Glyph(index))));
        }
        let last = grid_cell(left, top, 24);
        let centre = LogicalPoint {
            x: (last.left + last.right) / 2.0,
            y: (last.top + last.bottom) / 2.0,
        };
        assert_eq!(start.hit_test(centre), Some(Target::Picker(PickerHit::Glyph(24))));
    }

    #[test]
    fn letters_flow_into_the_last_row_when_it_has_room_else_take_a_row() {
        let (left, top) = (16.0, 153.0);
        let row = |index: usize| grid_cell(left, top, index).top;
        // 24 and 32 fill their rows; 31 leaves one cell, too narrow.
        for (count, rows) in [(24, 3), (32, 4), (31, 4)] {
            let (letters, row_top) = letters_place(count, left, top);
            assert_eq!(letters.left, left, "{count} glyphs");
            assert_eq!(letters.top, row_top, "{count} glyphs");
            assert_eq!(row_top, row(rows * 8), "{count} glyphs");
        }
        // 25 leaves seven cells: Letters sits beside the lone glyph, centred.
        let (letters, row_top) = letters_place(25, left, top);
        assert_eq!(letters.left, grid_cell(left, top, 25).left);
        assert_eq!(row_top, row(24));
        assert_eq!(letters.top, row_top + 6.0);
        assert!(letters.right <= grid_cell(left, top, 7).right);
    }

    #[test]
    fn letters_sit_on_the_last_glyph_row_beside_the_lone_glyph() {
        let (left, top) = (16.0, 153.0);
        let (letters, _) = letters_rect(left, top);
        let last = grid_cell(left, top, GLYPH_TOKENS.len() - 1);
        assert_eq!(GLYPH_TOKENS.len() % 8, 1, "the lone cell");
        assert!(letters.top >= last.top && letters.bottom <= last.bottom);
        assert!(letters.left >= last.right);
    }

    #[test]
    fn letters_sit_under_the_last_glyph_row_on_the_plain_picker() {
        let mut start = opened(Vec::new());
        start.open_app_picker(AppIconTarget::Path("C:/x.exe".to_owned()), "X".to_owned());
        assert!(!start.picking_for_account());
        record(&mut start);
        check(&start);
    }

    #[test]
    fn letters_sit_under_the_last_glyph_row_on_the_account_picker() {
        let mut start = opened(Vec::new());
        start.open_account_picker();
        assert!(start.picking_for_account());
        record(&mut start);
        check(&start);
    }
}
