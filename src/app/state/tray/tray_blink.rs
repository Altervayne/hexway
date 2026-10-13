//! A tray icon its app hides and shows again within a second keeps its slot:
//! for that second the slot stays on the bar, empty, so a blink never closes
//! and reopens a gap and nothing beside it moves.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::surface_timers::TRAY_BLINK_TIMER;
use super::cell_id;
use crate::platform::TraySnapshot;

/// How long a hidden icon's slot stays.
const BLINK: Duration = Duration::from_secs(1);

/// The icons `after` hides that `before` showed, each `(id, hidden)`, and
/// that are not blinking already in `held`.
fn newly_hidden(before: &[(u64, bool)], after: &[(u64, bool)], held: &[u64]) -> Vec<u64> {
    after
        .iter()
        .filter(|(id, hidden)| *hidden && !held.contains(id))
        .filter(|(id, _)| before.iter().any(|(shown, was_hidden)| shown == id && !was_hidden))
        .map(|(id, _)| *id)
        .collect()
}

impl AppState {
    /// Note the icons `snapshot` hides that the last hand-over showed, and
    /// forget the ones shown again or gone.
    pub(super) fn follow_tray_blinks(&mut self, snapshot: &TraySnapshot) {
        let states = |icons: &[crate::tray::LiveIcon<std::sync::Arc<crate::platform::TrayIconCopy>>]| -> Vec<(u64, bool)> {
            icons.iter().map(|icon| (cell_id(icon.key), icon.hidden)).collect()
        };
        let (before, after) = (states(&self.tray.live.icons), states(&snapshot.icons));
        let held: Vec<u64> = self.tray.blinking.iter().map(|(id, _)| *id).collect();
        let now = Instant::now();
        self.tray.blinking.extend(newly_hidden(&before, &after, &held).into_iter().map(|id| (id, now)));
        self.tray.blinking.retain(|(id, _)| after.contains(&(*id, true)));
        // The timer runs while any blink does; starting it again would push
        // every blink's end out.
        if held.is_empty() && !self.tray.blinking.is_empty() {
            let _ = self.host.handle().start_interval_timer(TRAY_BLINK_TIMER, BLINK);
        }
    }

    /// A blink's second ran out: the slots of icons still hidden close.
    pub(in crate::app::state) fn on_tray_blink_timer(&mut self) {
        self.tray.blinking.retain(|(_, at)| at.elapsed() < BLINK);
        if self.tray.blinking.is_empty() {
            self.host.handle().stop_timer(TRAY_BLINK_TIMER);
        }
        self.refresh_tray();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::newly_hidden;

    #[test]
    fn only_an_icon_shown_before_and_hidden_now_starts_a_blink() {
        let before = [(1, false), (2, true), (3, false)];
        let after = [(1, true), (2, true), (3, false), (4, true)];
        assert_eq!(newly_hidden(&before, &after, &[]), [1], "hidden already, shown still, or new: no blink");
        assert!(newly_hidden(&before, &after, &[1]).is_empty(), "a blink under way is not started again");
    }
}
