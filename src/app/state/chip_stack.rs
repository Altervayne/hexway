//! The chips that float over a screen: they are placed together, from the one
//! nearest a dock upwards, so none of them lies on another as one comes,
//! grows or goes. Without a dock each keeps its own place by its bar.

// -- Crate Imports --
use super::AppState;
use super::chip_dock_place::ChipRank;
use crate::platform::ScreenRectangle;

impl AppState {
    /// Where Start's window is, while it is open.
    pub(super) fn open_start_bounds(&self) -> Option<ScreenRectangle> {
        (self.start.visible && !self.start.closing).then(|| self.start.handle.screen_bounds())
    }

    fn run_rank(&self) -> ChipRank {
        if self.runs.chip.chip.asks() { ChipRank::RunQuestion } else { ChipRank::RunLine }
    }

    /// Where the chips up now that are placed before `rank` stand.
    pub(super) fn chips_under(&mut self, rank: ChipRank) -> Vec<ScreenRectangle> {
        let run_rank = self.run_rank();
        let mut under = Vec::new();
        for lower in ChipRank::ORDER.into_iter().filter(|lower| *lower < rank) {
            let notice = match lower {
                ChipRank::Trial => self.takeover.chip.as_mut(),
                _ => self.screens.notice_of(lower),
            };
            under.extend(notice.map(|notice| notice.handle.screen_bounds()));
            if lower == run_rank && self.runs.chip.shown {
                under.extend(self.runs.chip.bounds());
            }
        }
        under
    }

    /// Place and draw every chip up now, in their order.
    pub(super) fn stand_chips(&mut self) {
        if self.render_device_lost {
            return;
        }
        let start = self.open_start_bounds();
        let run = self.runs.chip.chip.is_shown() && !self.run_stands_in_bar();
        let run_rank = self.run_rank();
        let mut below = Vec::new();
        let mut failed = None;
        for rank in ChipRank::ORDER {
            if run && rank == run_rank {
                self.place_and_draw_chip(&below);
                below.extend(self.runs.chip.bounds());
                continue;
            }
            if matches!(rank, ChipRank::UpdateCard | ChipRank::UpdateLine) {
                below.extend(self.stand_update_card(rank, &below));
                continue;
            }
            let notice = match rank {
                ChipRank::Trial => self.takeover.chip.as_mut(),
                _ => self.screens.notice_of(rank),
            };
            let Some(notice) = notice else {
                continue;
            };
            let over = Some((start, below.as_slice()));
            match notice.place_and_draw(&self.render_device, &self.settings.palette, &self.bars, over) {
                Ok(placed) => below.extend(placed),
                Err(error) => failed = Some(error),
            }
        }
        if let Some(error) = failed {
            self.note_render_failure("chip draw failed", &error);
        }
    }
}
