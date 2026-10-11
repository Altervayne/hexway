//! The underline under a hive's members while its card is up: the card's bar
//! is handed the buttons holding the windows its members are bound to now,
//! and every bar lets go of them when the card goes.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_state::expanded_path;
use crate::config::HiveRecord;
use crate::platform::WindowHandle;

impl AppState {
    /// Underline on `bar` the buttons of `hive`'s members that are open.
    pub(in crate::app::state) fn underline_hive_members(&mut self, bar: WindowHandle, hive: &HiveRecord) {
        let windows: Vec<isize> = {
            let candidates = self.hive_candidates();
            self.hives
                .bindings
                .tentative(hive, &candidates, &expanded_path)
                .into_iter()
                .filter_map(|(_, at)| at.map(|at| candidates[at].window.bits()))
                .collect()
        };
        let slots: Vec<u64> = self
            .windows
            .slots_by_bar
            .iter()
            .find(|(shown_on, _)| *shown_on == bar)
            .map(|(_, slots)| {
                slots
                    .iter()
                    .filter(|slot| slot.windows.iter().any(|bits| windows.contains(bits)))
                    .map(|slot| slot.key)
                    .collect()
            })
            .unwrap_or_default();
        if let Some(instance) = self.bars.iter_mut().find(|instance| instance.handle == bar) {
            if instance.bar.set_member_underline(slots) {
                instance.handle.invalidate_all();
            }
        }
    }

    /// No bar underlines any member.
    pub(in crate::app::state) fn clear_member_underline(&mut self) {
        for instance in &mut self.bars {
            if instance.bar.set_member_underline(Vec::new()) {
                instance.handle.invalidate_all();
            }
        }
    }
}
