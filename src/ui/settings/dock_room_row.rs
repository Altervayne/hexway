//! Settings > Appearance's Making room row: what a dock does for a window that
//! needs its place, as pictures beside each other, the chosen one ringed in the
//! accent, each with its name and what it does. A click or Space and Enter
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
pub(super) const WAYS: [DockRoom; 3] = [DockRoom::MovesAside, DockRoom::Stays, DockRoom::AlwaysHides];

const GAP: f32 = 12.0;
/// The rings stand this far out of a picture, over the card's padding.
const RING: f32 = 4.0;
const RADIUS: f32 = 6.0;
const NAME_GAP: f32 = 10.0;
const NAME_LINE: f32 = 20.0;
const WORDS_LINE: f32 = 16.0;

/// What each way does, wrapped to its cell.
fn words(measure: &dyn Fn(&str) -> f32, catalog: &Catalog, width: f32) -> [Vec<String>; 3] {
    let room = cell_width(width).max(40.0);
    copy::DOCK_ROOM_WORDS.map(|key: TextKey| wrap(measure, catalog.text(key), room))
}

fn cell_width(width: f32) -> f32 {
    ((width - GAP * (WAYS.len() - 1) as f32) / WAYS.len() as f32).floor()
}

fn height(words: &[Vec<String>; 3]) -> f32 {
    let lines = words.iter().map(Vec::len).max().unwrap_or(0);
    RING + PICTURE_HEIGHT + NAME_GAP + NAME_LINE + lines as f32 * WORDS_LINE
}

/// The way chosen, by its place in the row.
pub(super) fn chosen(model: &SettingsModel) -> Option<usize> {
    WAYS.iter().position(|way| *way == model.settings.dock.room)
}

/// The room the row's pictures and words take in `room` of width.
pub(super) fn control_size(room: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> ControlSize {
    let caption = |text: &str| measure(text, TextStyle::Caption);
    ControlSize { width: room, height: height(&words(&caption, catalog, room)), forced_wide: true }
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
        let caption = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let lines = words(&caption, self.catalog, bounds.width());
        let (picked, width, now) = (chosen(&self.model), cell_width(bounds.width()), Instant::now());
        for (index, way) in WAYS.into_iter().enumerate() {
            let left = bounds.left + index as f32 * (width + GAP);
            let cell = LogicalRect { left, top: bounds.top, right: left + width, bottom: bounds.top + height(&lines) };
            let top = bounds.top + RING;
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
            for (row, words) in lines[index].iter().enumerate() {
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
