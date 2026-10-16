//! The badges on Start's tiles of running apps: each target a tile can show
//! running joined to its windows as a window button's are, grouped as the
//! bar groups them, then shown as a window list surface shows a badge, a
//! call's plate held still. Handed over at each open and again with every
//! window list, calm and change of Windows' badge switch while Start shows;
//! Start repaints only when a tile draws differently, and the clock's tick
//! steps a lane of unknown length.

// -- Crate Imports --
use super::super::AppState;
use crate::app::quiet::Calm;
use crate::app::windows::model::WindowEntry;

/// Whether the tiles' unknown lengths stand still, as the bar's do: while
/// the person presents, in Quiet mode or in Focus.
fn tiles_calm(calm: Calm, presenting: bool) -> bool {
    presenting || calm.is_on()
}

impl AppState {
    /// Start opens: its tiles' badges, with their overlay pictures asked for
    /// at Start's scale.
    pub(in crate::app::state) fn show_start_badges(&mut self) {
        self.request_overlay_pictures();
        self.hand_start_badges();
    }

    /// Start's tiles' badges again, while Start shows.
    pub(in crate::app::state) fn refresh_start_badges(&mut self) {
        if self.start.visible {
            self.hand_start_badges();
        }
    }

    /// The clock reached `second`: a tile's lane of unknown length steps
    /// while Start shows.
    pub(in crate::app::state) fn tick_start_badges(&mut self, second: u8) {
        if self.start.visible && self.start.start.tile_badge_tick(second) {
            self.start.handle.invalidate_all();
        }
    }

    /// Hand Start each running target's badge, repainting it when a tile
    /// draws differently.
    fn hand_start_badges(&mut self) {
        let model = &self.windows.model;
        let targets = self.start.start.running_targets();
        let badges = targets
            .into_iter()
            .map(|(target, ids)| {
                let entries: Vec<&WindowEntry> = ids.iter().filter_map(|id| model.entry(*id as isize)).collect();
                (target, self.surface_badge(self.entries_badge(&entries)))
            })
            .collect();
        let calm = tiles_calm(self.status.quiet.calm, self.status.quiet.presenting);
        if self.start.start.set_tile_badges(badges, calm) && self.start.visible {
            self.start.handle.invalidate_all();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::tiles_calm;
    use crate::app::quiet::Calm;
    use crate::config::QuietUntil;

    #[test]
    fn the_tiles_stand_still_in_every_calm_and_while_the_person_presents() {
        assert!(!tiles_calm(Calm::Off, false));
        assert!(tiles_calm(Calm::Off, true), "presenting with the calm switch off still stills them, as on the bar");
        assert!(tiles_calm(Calm::Quiet(QuietUntil::ByHand), false));
        assert!(tiles_calm(Calm::Presenting, false));
        assert!(tiles_calm(Calm::Focus { started: 0, until: 60 }, false));
    }
}
