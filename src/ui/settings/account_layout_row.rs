//! Settings > Start's Account layout row: Start's seven layouts as
//! thumbnails in a grid of four columns, the chosen one in the accent. A
//! click or Space and Enter choose one and apply it at once, the arrows move
//! along the grid, and the whole grid is one Tab stop. The notch says it is
//! not drawn while the main screen's bar is on top, and stays choosable.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::account_layout_thumb::{THUMB_HEIGHT, THUMB_WIDTH, draw_thumb};
use super::control_size::ControlSize;
use super::copy;
use super::model::SettingsModel;
use super::outcome::SettingsOutcome;
use super::rows::RowId;
use super::target::Target;
use super::values::choice_step;
use crate::config::{AccountLayout, DockEdge, DockStart, Edit, SettingKey};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::{draw_focus_ring, wrap};

/// The layouts in the order the grid lists them, each with its name.
pub(super) const LAYOUTS: [(AccountLayout, TextKey); 7] = [
    (AccountLayout::Compact, copy::ACCOUNT_LAYOUT_CHOICES[0]),
    (AccountLayout::Row, copy::ACCOUNT_LAYOUT_CHOICES[1]),
    (AccountLayout::TwoLines, copy::ACCOUNT_LAYOUT_CHOICES[3]),
    (AccountLayout::Stacked, copy::ACCOUNT_LAYOUT_CHOICES[2]),
    (AccountLayout::Notch, copy::ACCOUNT_LAYOUT_CHOICES[4]),
    (AccountLayout::InSearch, copy::ACCOUNT_LAYOUT_CHOICES[5]),
    (AccountLayout::Footer, copy::ACCOUNT_LAYOUT_CHOICES[6]),
];

/// Where the notch sits in the grid, which carries the note.
const NOTCH: usize = 4;
const COLUMNS: usize = 4;
const GAP: f32 = 8.0;
/// A cell's padding around its thumbnail, and the gap above its words.
const PAD_TOP: f32 = 6.0;
const PAD_SIDE: f32 = 4.0;
const PAD_BOTTOM: f32 = 4.0;
const WORDS_GAP: f32 = 2.0;
const WORDS_LINE: f32 = 16.0;
const CELL_RADIUS: f32 = 6.0;

/// The words under each cell, wrapped to the cell's width: a name each, and
/// the note under the notch's.
struct Words {
    names: [Vec<String>; 7],
    note: Vec<String>,
}

impl Words {
    fn of(measure: &dyn Fn(&str) -> f32, catalog: &Catalog, (width, noted): (f32, bool)) -> Words {
        let room = (cell_width(width) - PAD_SIDE * 2.0).max(40.0);
        let wrapped = |key: TextKey| match wrap(measure, catalog.text(key), room) {
            lines if lines.is_empty() => vec![String::new()],
            lines => lines,
        };
        Words {
            names: LAYOUTS.map(|(_, name)| wrapped(name)),
            note: if noted { wrapped(copy::ACCOUNT_LAYOUT_NO_TOP_BAR) } else { Vec::new() },
        }
    }

    fn line_count(&self, index: usize) -> usize {
        self.names[index].len() + if index == NOTCH { self.note.len() } else { 0 }
    }

    /// The height of grid row `row`: its tallest cell's.
    fn row_height(&self, row: usize) -> f32 {
        let cells = row * COLUMNS..((row + 1) * COLUMNS).min(LAYOUTS.len());
        let lines = cells.map(|index| self.line_count(index)).max().unwrap_or(0);
        PAD_TOP + THUMB_HEIGHT + WORDS_GAP + lines as f32 * WORDS_LINE + PAD_BOTTOM
    }
}

fn cell_width(width: f32) -> f32 {
    ((width - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32).floor()
}

/// Cell `index` of the grid in `bounds`.
fn cell_rect(bounds: LogicalRect, words: &Words, index: usize) -> LogicalRect {
    let (row, column) = (index / COLUMNS, index % COLUMNS);
    let width = cell_width(bounds.width());
    let left = bounds.left + column as f32 * (width + GAP);
    let top = bounds.top + if row == 0 { 0.0 } else { words.row_height(0) + GAP };
    LogicalRect {
        left,
        top,
        right: left + width,
        bottom: top + words.row_height(row),
    }
}

/// The cell above or below `index`: below the last column of the first line
/// is the last cell, and past the grid's ends there is none.
pub(super) fn neighbour(index: usize, down: bool) -> Option<usize> {
    if down {
        (index < COLUMNS).then(|| (index + COLUMNS).min(LAYOUTS.len() - 1))
    } else {
        index.checked_sub(COLUMNS)
    }
}

/// The cell choosing `layout` is, by its place in the grid.
pub(super) fn chosen(model: &SettingsModel) -> Option<usize> {
    LAYOUTS.iter().position(|(layout, _)| *layout == model.settings.account.layout)
}

/// Whether the main screen's bar is on top of its screen, where Start never
/// draws the notch.
pub(super) fn main_bar_on_top(model: &SettingsModel) -> bool {
    let main = model.screens.iter().find(|line| line.bar.is_main);
    main.is_some_and(|line| {
        let corner = line.bar.is_dock_form() && model.settings.dock.start == DockStart::Corner;
        corner || line.bar.shown_edge() == DockEdge::Top
    })
}

/// The room the grid takes in `room` of width.
pub(super) fn control_size(
    model: &SettingsModel,
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> ControlSize {
    let caption = |text: &str| measure(text, TextStyle::Caption);
    let words = Words::of(&caption, catalog, (room, main_bar_on_top(model)));
    ControlSize {
        width: room,
        height: words.row_height(0) + GAP + words.row_height(1),
        forced_wide: true,
    }
}

impl SettingsView {
    /// Choose the layout at `index` of the grid.
    pub(in crate::ui) fn choose_account_layout(&mut self, index: usize) -> SettingsOutcome {
        let Some(&(layout, name)) = LAYOUTS.get(index) else {
            return SettingsOutcome::unchanged();
        };
        if self.model.settings.is_locked(SettingKey::AccountLayout) {
            return SettingsOutcome::unchanged();
        }
        if chosen(&self.model) == Some(index) {
            return SettingsOutcome::redraw(true);
        }
        let label = choice_step(copy::ACCOUNT_LAYOUT_STEP).with_copy("choice", name);
        self.commit_edits((vec![Edit::AccountLayout(layout)], label), Some(RowId::AccountLayout))
    }

    /// Up or Down on the grid: the cell above or below, chosen at once.
    /// `None` at the grid's edge, where the key scrolls the page.
    pub(in crate::ui) fn account_layout_arrow(&mut self, index: usize, down: bool) -> Option<SettingsOutcome> {
        let next = neighbour(index, down)?;
        let target = Target::Segment(RowId::AccountLayout, next);
        self.focus = Some(target);
        Some(self.activate(target, Instant::now()))
    }

    /// Draw the grid in `bounds`, and record where each cell answers.
    pub(in crate::ui) fn draw_account_layouts(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let caption = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let words = Words::of(&caption, self.catalog, (bounds.width(), main_bar_on_top(&self.model)));
        let picked = chosen(&self.model);
        for (index, (layout, _)) in LAYOUTS.into_iter().enumerate() {
            let cell = cell_rect(bounds, &words, index);
            let target = Target::Segment(RowId::AccountLayout, index);
            let on = picked == Some(index);
            let ink = match (disabled, on) {
                (true, _) => palette.text_disabled,
                (false, true) => palette.accent,
                (false, false) => palette.text_secondary,
            };
            let fill = match (disabled, on, self.hover == Some(target)) {
                (false, true, _) => palette.accent_wash,
                (false, false, true) => palette.plate_hover,
                _ => palette.surface_control,
            };
            context.fill_shape(&self.plate(cell, CELL_RADIUS), Fill::Solid(fill))?;
            if on {
                let inside = LogicalRect {
                    left: cell.left + 1.0,
                    top: cell.top + 1.0,
                    right: cell.right - 1.0,
                    bottom: cell.bottom - 1.0,
                };
                context.stroke_shape(&self.plate(inside, CELL_RADIUS - 1.0), 2.0, ink)?;
            } else {
                context.outline_shape(&self.plate(cell, CELL_RADIUS), palette.stroke_subtle)?;
            }
            let corner = LogicalPoint {
                x: (cell.left + (cell.width() - THUMB_WIDTH) / 2.0).round(),
                y: cell.top + PAD_TOP,
            };
            draw_thumb(context, layout, corner, ink)?;
            let name_ink = if disabled { palette.text_disabled } else { palette.text_primary };
            let note_ink = if disabled { palette.text_disabled } else { palette.text_tertiary };
            let lines = words.names[index].iter().map(|line| (line, name_ink));
            let note = words.note.iter().filter(|_| index == NOTCH).map(|line| (line, note_ink));
            let first = corner.y + THUMB_HEIGHT + WORDS_GAP;
            for (row, (line, ink)) in lines.chain(note).enumerate() {
                let top = first + row as f32 * WORDS_LINE;
                let line_box = LogicalRect {
                    left: cell.left + PAD_SIDE,
                    top,
                    right: cell.right - PAD_SIDE,
                    bottom: top + WORDS_LINE,
                };
                context.draw_text(line, TextStyle::Caption, line_box, ink, TextAlignment::Center)?;
            }
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, cell, CELL_RADIUS)?;
            }
            if !disabled {
                self.hits.push((cell, target));
            }
        }
        Ok(())
    }
}
