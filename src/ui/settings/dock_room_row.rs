//! Settings > Appearance's Making room row: what a dock does for a window that
//! needs its place, as pictures beside each other, the chosen one ringed in the
//! accent, each with its name and what it does. Where the four are too narrow
//! for their words they stand in two rows of two. A click or Space and Enter
//! choose one and apply it at once, the arrows move along them, and the row is
//! one Tab stop. A picture under the pointer plays its way once.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::SettingsView;
use super::control_size::ControlSize;
use super::copy;
use super::dock_room_picture::{PICTURE_HEIGHT, PLAY, draw_picture};
use super::model::SettingsModel;
use super::outcome::SettingsOutcome;
use super::rows::RowId;
use super::target::Target;
use super::values::choice_step;
use crate::config::{DockRoom, Edit, SettingKey};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, MotionScale, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::wrap;

/// The ways the row offers, in its order, which its words follow.
pub(super) const WAYS: [DockRoom; 4] = [DockRoom::MovesAside, DockRoom::SpreadsOut, DockRoom::Stays, DockRoom::AlwaysHides];

const GAP: f32 = 12.0;
/// From the words of one row of pictures to the rings of the next.
const ROW_GAP: f32 = 12.0;
/// The rings stand this far out of a picture, over the card's padding.
const RING: f32 = 4.0;
const RADIUS: f32 = 6.0;
const NAME_GAP: f32 = 10.0;
const NAME_LINE: f32 = 20.0;
const WORDS_LINE: f32 = 16.0;
/// The most lines of words under a picture of a single row.
const MOST_LINES: usize = 3;

/// How the ways stand in one width.
pub(super) struct Ways {
    pub(super) columns: usize,
    pub(super) cell_width: f32,
    /// What each does, wrapped to its cell.
    pub(super) words: [Vec<String>; WAYS.len()],
}

impl Ways {
    /// All in one row while every name and its words fit there, else in two.
    pub(super) fn of(width: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> Ways {
        let one = Ways::in_columns(WAYS.len(), width, measure, catalog);
        let named = copy::DOCK_ROOM_CHOICES.iter().all(|name| measure(catalog.text(*name), TextStyle::Body).ceil() <= one.cell_width);
        if named && one.words.iter().all(|lines| lines.len() <= MOST_LINES) {
            return one;
        }
        Ways::in_columns(WAYS.len() / 2, width, measure, catalog)
    }

    fn in_columns(columns: usize, width: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> Ways {
        let cell_width = ((width - GAP * (columns - 1) as f32) / columns as f32).floor();
        let caption = |text: &str| measure(text, TextStyle::Caption);
        let words = copy::DOCK_ROOM_WORDS.map(|key: TextKey| wrap(&caption, catalog.text(key), cell_width.max(40.0)));
        Ways { columns, cell_width, words }
    }

    /// The height of each row of pictures, as its longest words make it.
    fn row_heights(&self) -> impl Iterator<Item = f32> + '_ {
        self.words.chunks(self.columns).map(|row| {
            let lines = row.iter().map(Vec::len).max().unwrap_or(0);
            RING + PICTURE_HEIGHT + NAME_GAP + NAME_LINE + lines as f32 * WORDS_LINE
        })
    }

    fn height(&self) -> f32 {
        self.row_heights().map(|height| height + ROW_GAP).sum::<f32>() - ROW_GAP
    }

    /// The cell of the way at `index`, the row standing at `left` and `top`.
    fn cell(&self, index: usize, left: f32, top: f32) -> LogicalRect {
        let (row, column) = (index / self.columns, index % self.columns);
        let left = left + column as f32 * (self.cell_width + GAP);
        let top = top + self.row_heights().take(row).map(|height| height + ROW_GAP).sum::<f32>();
        let height = self.row_heights().nth(row).unwrap_or(0.0);
        LogicalRect { left, top, right: left + self.cell_width, bottom: top + height }
    }
}

/// The way chosen, by its place in the row.
pub(super) fn chosen(model: &SettingsModel) -> Option<usize> {
    WAYS.iter().position(|way| *way == model.settings.dock.room)
}

/// The room the row's pictures and words take in `room` of width.
pub(super) fn control_size(room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> ControlSize {
    ControlSize { width: room, height: Ways::of(room, measure, catalog).height(), forced_wide: true }
}

impl SettingsView {
    /// Choose the way at `index` of the row.
    pub(in crate::ui) fn choose_dock_room(&mut self, index: usize) -> SettingsOutcome {
        let Some(&way) = WAYS.get(index) else {
            return SettingsOutcome::unchanged();
        };
        if self.model.settings.is_locked(SettingKey::DockRoom) || super::dock_rows::waits_on_dock(&self.model, 0, RowId::DockRoom) {
            return SettingsOutcome::unchanged();
        }
        if chosen(&self.model) == Some(index) {
            return SettingsOutcome::redraw(true);
        }
        let label = choice_step(copy::DOCK_ROOM_STEP).with_copy("choice", copy::DOCK_ROOM_CHOICES[index]);
        self.commit_edits((vec![Edit::DockRoom(way)], label), Some(RowId::DockRoom))
    }

    /// Up or Down on the way at `index`: the one above or below, chosen at
    /// once. `None` where there is none, and the key scrolls the page.
    pub(super) fn dock_room_arrow(&mut self, index: usize, down: bool, now: Instant) -> Option<SettingsOutcome> {
        let at = |wanted: usize| self.hits.iter().find(|(_, target)| *target == Target::Segment(RowId::DockRoom, wanted)).map(|(cell, _)| *cell);
        let from = at(index)?;
        let beyond = |cell: LogicalRect| cell.left == from.left && if down { cell.top > from.top } else { cell.top < from.top };
        let next = (0..WAYS.len()).find(|other| at(*other).is_some_and(beyond))?;
        let target = Target::Segment(RowId::DockRoom, next);
        self.focus = Some(target);
        Some(self.activate(target, now))
    }

    /// The pointer went to `hover`: a picture it newly reached starts to play.
    pub(super) fn follow_dock_room_hover(&mut self, now: Instant) {
        let over = match self.hover {
            Some(Target::Segment(RowId::DockRoom, index)) if self.motion_scale == MotionScale::Full => Some(index),
            _ => None,
        };
        if over != self.room_play.map(|(index, _)| index) {
            self.room_play = over.map(|index| (index, now));
        }
    }

    /// How long until the picture that plays needs its next frame; `None` while
    /// none plays.
    pub fn picture_frame(&self, now: Instant) -> Option<Duration> {
        let (_, since) = self.room_play?;
        (now.saturating_duration_since(since) < PLAY).then_some(Duration::from_millis(15))
    }

    /// Draw the ways in `bounds`, and record where each answers.
    pub(in crate::ui) fn draw_dock_rooms(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let ways = Ways::of(bounds.width(), &|text, style| context.measure_text(text, style).width, self.catalog);
        let (picked, now) = (chosen(&self.model), Instant::now());
        for (index, way) in WAYS.into_iter().enumerate() {
            let cell = ways.cell(index, bounds.left, bounds.top);
            let (left, top) = (cell.left, cell.top + RING);
            let view = LogicalRect { left, top, right: cell.right, bottom: top + PICTURE_HEIGHT };
            let target = Target::Segment(RowId::DockRoom, index);
            let played = self.room_play.filter(|(playing, _)| *playing == index).map_or(1.0, |(_, since)| {
                (now.saturating_duration_since(since).as_secs_f32() / PLAY.as_secs_f32()).min(1.0)
            });
            draw_picture(context, palette, (view, self.style), way, played)?;
            if disabled {
                let veil = palette.surface_raised.with_alpha(0.6);
                context.fill_shape(&self.plate(view, RADIUS), Fill::Solid(veil))?;
            }
            let ring = match (self.shows_focus(target), picked == Some(index)) {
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
            let line = |top: f32, height: f32| LogicalRect { left, top, right: cell.right, bottom: top + height };
            let ink = |live| if disabled { palette.text_disabled } else { live };
            let first = view.bottom + NAME_GAP;
            let name = self.catalog.text(copy::DOCK_ROOM_CHOICES[index]);
            context.draw_text(name, TextStyle::Body, line(first, NAME_LINE), ink(palette.text_primary), TextAlignment::Leading)?;
            for (row, words) in ways.words[index].iter().enumerate() {
                let below = line(first + NAME_LINE + row as f32 * WORDS_LINE, WORDS_LINE);
                context.draw_text(words, TextStyle::Caption, below, ink(palette.text_secondary), TextAlignment::Leading)?;
            }
            if !disabled {
                self.hits.push((cell, target));
            }
        }
        Ok(())
    }
}
