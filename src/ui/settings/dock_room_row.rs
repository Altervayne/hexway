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
use super::dock_room_picture::{PLAY, draw_picture};
use super::model::SettingsModel;
use super::outcome::SettingsOutcome;
use super::picture_cells::{PictureCell, PictureCells};
use super::rows::RowId;
use super::target::Target;
use super::values::choice_step;
use crate::config::{DockRoom, Edit, SettingKey};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, MotionScale, RenderContext, TextStyle};

/// The ways the row offers, in its order, which its words follow.
pub(super) const WAYS: [DockRoom; 4] = [DockRoom::MovesAside, DockRoom::SpreadsOut, DockRoom::Stays, DockRoom::AlwaysHides];

/// How the ways stand in `width`: in one row, or two rows of two.
pub(super) fn ways(width: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> PictureCells {
    PictureCells::of(width, (&copy::DOCK_ROOM_CHOICES, &copy::DOCK_ROOM_WORDS, WAYS.len() / 2), measure, catalog)
}

/// The way chosen, by its place in the row.
pub(super) fn chosen(model: &SettingsModel) -> Option<usize> {
    WAYS.iter().position(|way| *way == model.settings.dock.room)
}

/// The room the row's pictures and words take in `room` of width.
pub(super) fn control_size(room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> ControlSize {
    ControlSize { width: room, height: ways(room, measure, catalog).height(), forced_wide: true }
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
        let ways = ways(bounds.width(), &|text, style| context.measure_text(text, style).width, self.catalog);
        let (picked, now, style) = (chosen(&self.model), Instant::now(), self.style);
        for (index, way) in WAYS.into_iter().enumerate() {
            let played = self.room_play.filter(|(playing, _)| *playing == index).map_or(1.0, |(_, since)| {
                (now.saturating_duration_since(since).as_secs_f32() / PLAY.as_secs_f32()).min(1.0)
            });
            let cell = PictureCell {
                bounds: ways.cell(index, bounds.left, bounds.top),
                target: Target::Segment(RowId::DockRoom, index),
                name: copy::DOCK_ROOM_CHOICES[index],
                words: &ways.words[index],
                chosen: picked == Some(index),
                disabled,
            };
            self.draw_picture_cell(context, palette, cell, |context, view| draw_picture(context, palette, (view, style), way, played))?;
        }
        Ok(())
    }
}
