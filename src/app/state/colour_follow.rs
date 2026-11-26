//! Following Windows' light or dark switch. One switch sends several
//! `WM_SETTINGCHANGE` broadcasts naming the colour set, so each arms (and
//! restarts) one host timer, and the fact is read once when the burst has
//! gone quiet. A fact that differs from the one held is stored and resolved
//! again through the settings' own reconcile, which repaints every window
//! when the palette changed; with a mode that is not `system` the palette
//! does not move and nothing redraws. A switch that crossfades the windows
//! times one more host timer, which releases the faded frames once the fades
//! have run.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::AppState;
use super::reconcile::ReconcileCause;
use crate::platform::{TimerId, WindowHandle, system_uses_light_theme};

/// The one-shot host timer that waits out a burst of colour broadcasts, and
/// its wait.
const COLOUR_SETTLE_TIMER: TimerId = TimerId(68);
const COLOUR_SETTLE: Duration = Duration::from_millis(300);

/// The one-shot host timer that releases the frames a crossfade faded out.
const CROSSFADE_SETTLE_TIMER: TimerId = TimerId(69);

/// The ground fact to store when `read` differs from the `stored` one.
fn fact_to_follow(stored: bool, read: bool) -> Option<bool> {
    (stored != read).then_some(read)
}

impl AppState {
    /// Windows said its colour set changed: wait for the burst to end. Armed
    /// again, the wait starts over.
    pub(super) fn on_colour_set_changed(&mut self) {
        if let Err(error) = self.host.handle().start_interval_timer(COLOUR_SETTLE_TIMER, COLOUR_SETTLE) {
            eprintln!("hexway: the colour switch could not be timed: {error}");
        }
    }

    /// The settle on `window`, when `timer` is it: read the fact once and
    /// follow it; or the crossfade's, when it is that one. Returns whether
    /// `timer` was either.
    pub(super) fn on_colour_settle_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if window != self.host.handle() {
            return false;
        }
        if timer == CROSSFADE_SETTLE_TIMER {
            self.settle_crossfades();
            return true;
        }
        if timer != COLOUR_SETTLE_TIMER {
            return false;
        }
        window.stop_timer(COLOUR_SETTLE_TIMER);
        if let Some(light) = fact_to_follow(self.settings.system_uses_light, system_uses_light_theme()) {
            self.settings.system_uses_light = light;
            self.reconcile(ReconcileCause::SettingsChange);
        }
        true
    }

    /// Release the frames whose crossfade has run, and wait again for the
    /// rest, or for a frame that can still take the fade.
    pub(super) fn settle_crossfades(&mut self) {
        let host = self.host.handle();
        host.stop_timer(CROSSFADE_SETTLE_TIMER);
        match self.render_device.settle_crossfades() {
            Ok(None) => {}
            Ok(Some(wait)) => {
                if let Err(error) = host.start_interval_timer(CROSSFADE_SETTLE_TIMER, wait) {
                    eprintln!("hexway: the crossfade could not be timed: {error}");
                }
            }
            Err(error) => self.note_render_failure("crossfade settle failed", &error),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COLOUR_SETTLE, fact_to_follow};

    /// The instants a one-shot timer restarted by each broadcast fires at.
    fn firings(broadcasts: &[u128]) -> Vec<u128> {
        let wait = COLOUR_SETTLE.as_millis();
        let mut fired = Vec::new();
        for (index, at) in broadcasts.iter().enumerate() {
            if broadcasts.get(index + 1).is_none_or(|next| next - at >= wait) {
                fired.push(at + wait);
            }
        }
        fired
    }

    #[test]
    fn broadcasts_within_the_wait_of_each_other_resolve_once() {
        assert_eq!(firings(&[0, 100, 250]), [550]);
        assert_eq!(firings(&[0, 100, 250, 900]), [550, 1200], "a later switch resolves again");
        assert_eq!(COLOUR_SETTLE.as_millis(), 300);
    }

    #[test]
    fn a_fact_equal_to_the_stored_one_resolves_nothing() {
        assert_eq!(fact_to_follow(false, false), None);
        assert_eq!(fact_to_follow(true, true), None);
        assert_eq!(fact_to_follow(false, true), Some(true));
        assert_eq!(fact_to_follow(true, false), Some(false));
    }
}
