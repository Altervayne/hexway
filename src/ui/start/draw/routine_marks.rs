//! A routine's tile marks: its station strip, one station per step (up to
//! eight), quiet at rest, lighting as a run goes (finished stations in the
//! accent, the current one an accent outline, a failed one critical); a small
//! tile shows only a progress line during a run. A routine whose last run
//! stopped on a failure wears the critical pip until it runs again.

// -- Crate Imports --
use crate::config::{StartTile, TileSize, TileTarget};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::run_chip::{StationState, draw_critical_pip, draw_stations};
use crate::ui::start::Start;

/// The most stations a strip shows.
const MAXIMUM_STATIONS: usize = 8;

impl Start {
    pub(super) fn draw_routine_marks(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tile: &StartTile,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(target @ TileTarget::Routine(id)) = &tile.target else {
            return Ok(());
        };
        let steps = self
            .runs
            .commands
            .find(target)
            .map_or(0, |command| command.steps);
        let progress = self
            .runs
            .progress
            .as_ref()
            .filter(|progress| progress.routine == *id);
        let running = progress.filter(|progress| !progress.stations.is_empty() && !progress.failed);
        let mut stations: Vec<StationState> = match progress {
            Some(progress) if !progress.stations.is_empty() => progress.stations.clone(),
            _ => vec![StationState::Pending; steps],
        };
        stations.truncate(MAXIMUM_STATIONS);
        let strip = match tile.size {
            TileSize::Small => None,
            TileSize::Medium => Some((24.0, 78.0, 40.0)),
            TileSize::Wide => Some((60.0, 70.0, 108.0)),
            TileSize::Large => Some((16.0, 168.0, 152.0)),
        };
        match strip {
            Some((left, top, width)) if !stations.is_empty() => {
                draw_stations(
                    context,
                    palette,
                    &stations,
                    bounds.left + left,
                    width,
                    bounds.top + top,
                )?;
            }
            None if running.is_some() => {
                let done = stations
                    .iter()
                    .filter(|station| **station == StationState::Done)
                    .count();
                let total = stations.len().max(1) as f32;
                let left = bounds.left + 8.0;
                let line = LogicalRect {
                    left,
                    top: bounds.bottom - 6.0,
                    right: left + 24.0,
                    bottom: bounds.bottom - 4.0,
                };
                context.fill_rect(line, palette.stroke_strong)?;
                let filled = LogicalRect {
                    right: left + (24.0 * done as f32 / total).round(),
                    ..line
                };
                context.fill_rect(filled, palette.accent)?;
            }
            _ => {}
        }
        if progress.is_some_and(|progress| progress.failed) {
            let at = if tile.size == TileSize::Small {
                2.0
            } else {
                4.0
            };
            draw_critical_pip(context, palette, bounds.left + at, bounds.top + at + 4.5)?;
        }
        Ok(())
    }
}
