//! Where the update's card and line go and whether the desk has room for
//! them: at the end of the main bar, where Hexsnap's chip goes, or above its
//! screen's dock with the other chips there.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_parts::{dock_part, notice_part};
use super::super::chip_dock_place::{ChipRank, chip_above_dock};
use super::super::chip_place::overlaps;
use super::super::screen_tool::snap_chip_place::snap_chip_placement;
use super::card_window::{Shown, Spot};
use super::gate::DeskFacts;
use crate::platform::{ScreenRectangle, enumerate_monitors, exclusive_fullscreen_front, fullscreen_app_front, session_locked};
use crate::render::{DpiScale, LogicalSize};
use crate::ui::{UPDATE_CARD_SIZE, update_line_size};

/// Its inset from the work area's corner.
const INSET: f32 = 16.0;

impl AppState {
    /// Where the window shows above a dock, while it does.
    pub(super) fn stacked_card_place(&self) -> Option<ScreenRectangle> {
        let (_, spot) = self.update.window.as_ref()?.shown.as_ref()?;
        spot.stacked.then_some(spot.place)
    }

    /// Move the window above its dock over the chips `below`, while it shows
    /// what goes at `rank`, and return where it stands.
    pub(in crate::app::state) fn stand_update_card(&mut self, rank: ChipRank, below: &[ScreenRectangle]) -> Option<ScreenRectangle> {
        let (shown, spot) = self.update.window.as_ref()?.shown.clone()?;
        if !spot.stacked || shown.rank() != rank {
            return None;
        }
        let spot = self.update_spot(&shown, below)?;
        self.show_update_card(shown, spot, false)?;
        Some(spot.place)
    }

    /// Where the window goes to show `shown`: by the main screen's bar, the
    /// top one of two, as Hexsnap's chip does; above its screen's dock, over
    /// the chips `below`, when it has one.
    pub(super) fn update_spot(&self, shown: &Shown, below: &[ScreenRectangle]) -> Option<Spot> {
        let main = self.bars.iter().position(|bar| bar.spec.is_main);
        let bar = main.and_then(|index| {
            [notice_part(&self.bars, index), index].into_iter().map(|index| &self.bars[index]).find(|bar| bar.shown)
        });
        let (docked, work_area, dpi) = match bar {
            Some(bar) => {
                let stand = bar.stand();
                (Some((bar.spec.edge, stand.bounds)), stand.work_area, bar.dpi)
            }
            None => {
                let monitor = enumerate_monitors().ok()?.into_iter().find(|monitor| monitor.is_primary)?;
                (None, monitor.work_area, monitor.dpi)
            }
        };
        let scale = DpiScale::from_dots_per_inch(dpi);
        let LogicalSize { width, height } = match shown {
            Shown::Card(_) => UPDATE_CARD_SIZE,
            Shown::Line(words) => {
                update_line_size(&self.render_device.text_core().measure_context(), words, self.catalog())
            }
        };
        let pixels = (scale.logical_to_physical(width), scale.logical_to_physical(height));
        if let Some(dock) = main.and_then(|index| dock_part(&self.bars, index)).map(|index| &self.bars[index]) {
            let over = (dock.band(), DpiScale::from_dots_per_inch(dock.dpi));
            let place = chip_above_dock(over, dock.stand().work_area, pixels, self.open_start_bounds(), below);
            return Some(Spot { place, dpi: dock.dpi, edge: Some(dock.spec.edge), stacked: true });
        }
        let place = snap_chip_placement(docked, work_area, pixels, scale.logical_to_physical(INSET));
        Some(Spot { place, dpi, edge: docked.map(|(edge, _)| edge), stacked: false })
    }

    /// What the desk has against a card at `spot` now.
    pub(super) fn update_desk(&self, spot: Spot) -> DeskFacts {
        let on_covered_bar = self.bars.iter().any(|bar| bar.spec.is_main && self.runs.chip.covered.contains(&bar.handle));
        let quiet = &self.status.quiet;
        DeskFacts {
            fullscreen: on_covered_bar || fullscreen_app_front() || exclusive_fullscreen_front(),
            quiet: quiet.calm.is_on() || quiet.presenting,
            screen_tool: self.screen_tool.holds_bars(),
            other_card: self.notice_stands()
                || self.screen_tool.chip_stands()
                // Above a dock the run chip and the card make room for each other.
                || !spot.stacked && self.runs.chip.bounds().is_some_and(|chip| overlaps(chip, spot.place)),
            device_lost: self.render_device_lost,
            displays_settling: self.topology_settling,
            locked: session_locked() == Some(true),
            quitting: self.screen_tool.quitting(),
        }
    }
}
