//! Every hotkey kept in step with the settings at once: Start's, put back's,
//! each hive's and Print Screen's. Each registration no longer wanted is let
//! go before any new one is made, so a chord moving from one of Hexway's
//! hotkeys to another is free when its new holder asks for it. At startup a
//! chord can still be held for a moment by a Hexway that is ending itself, so
//! what could not be registered is tried again 1 s and 3 s later, quietly,
//! and said only when the last try fails too. Print Screen keeps out of those
//! tries and has its own, on the same steps (`print_screen_key`).

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::AppState;
use super::hive_state::HotkeyUse;
use super::timers::HOTKEY_RETRY_TIMER;
use crate::config::{HotkeyChord, HotkeySetting};

/// Which of Hexway's hotkeys holds a chord.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HotkeyHolder {
    Start,
    Numbered(HotkeyUse),
}

/// How long after each startup try the next one waits.
const RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(2)];

/// Where the startup tries stand: how many have run, and whether failures
/// wait to be said until the last one; and the Start hotkey's last failure
/// said, so it is said once.
#[derive(Debug, Default)]
pub(super) struct HotkeyRetry {
    tries: usize,
    quiet: bool,
    pub(super) said: Option<String>,
}

/// What follows a startup try.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RetryStep {
    /// Every hotkey is registered.
    Done,
    Again(Duration),
    /// The last try failed too: say what is missing.
    Report,
}

/// What follows try number `done` (0 for the first) that left a hotkey
/// `missing`.
pub(super) fn retry_step(done: usize, missing: bool) -> RetryStep {
    if !missing {
        return RetryStep::Done;
    }
    RETRY_DELAYS
        .get(done)
        .map_or(RetryStep::Report, |delay| RetryStep::Again(*delay))
}

/// The holders whose registration must go: each held chord the settings no
/// longer give that holder.
pub(super) fn releases(
    held: &[(HotkeyHolder, HotkeyChord)],
    wanted: &[(HotkeyHolder, HotkeyChord)],
) -> Vec<HotkeyHolder> {
    held.iter()
        .filter(|registration| !wanted.contains(registration))
        .map(|(holder, _)| holder.clone())
        .collect()
}

impl AppState {
    /// This Hexway is the one that stays: register its hotkeys, trying again
    /// what fails.
    pub fn after_started(&mut self) {
        self.hotkey_retry.tries = 0;
        self.hotkey_retry.quiet = true;
        self.sync_hotkeys();
        self.follow_retry();
        self.follow_pop_outs();
        self.offer_new_screen_notice();
        self.say_start_net(crate::config::StartNet::Clear);
        self.recover_recordings();
        self.look_at_sound();
        super::setup::open_setup_and_takeover(self);
    }

    /// A startup retry is due.
    pub(super) fn on_hotkey_retry(&mut self) {
        self.host.handle().stop_timer(HOTKEY_RETRY_TIMER);
        self.hotkey_retry.tries += 1;
        self.sync_hotkeys();
        self.follow_retry();
    }

    /// Schedule the next try, or say what is still missing after the last.
    fn follow_retry(&mut self) {
        match retry_step(self.hotkey_retry.tries, self.hotkeys_missing()) {
            RetryStep::Again(delay) => {
                let _ = self
                    .host
                    .handle()
                    .start_interval_timer(HOTKEY_RETRY_TIMER, delay);
            }
            RetryStep::Done => {
                self.hotkey_retry.quiet = false;
                self.apply_settings_change();
            }
            RetryStep::Report => {
                self.hotkey_retry.quiet = false;
                self.sync_hotkeys();
                // A hotkey lost for good may leave the net to keep Start
                // reachable.
                self.apply_settings_change();
            }
        }
    }

    /// Whether failures wait to be said, while startup tries remain.
    pub(super) fn hotkey_failures_quiet(&self) -> bool {
        self.hotkey_retry.quiet
    }

    /// Whether a hotkey the settings ask for is not registered.
    fn hotkeys_missing(&self) -> bool {
        let start_missing = match self.settings.effective.start_hotkey {
            HotkeySetting::Chord(chord) => {
                self.hotkey
                    .as_ref()
                    .map(|registration| registration.chord())
                    != Some(chord)
            }
            HotkeySetting::Off => false,
        };
        start_missing
            || self.wanted_hive_hotkeys().iter().any(|(usage, chord)| {
                !self
                    .hives
                    .hotkeys
                    .iter()
                    .any(|held| held.usage == *usage && held.chord == *chord)
            })
    }

    /// Bring every hotkey registration in step with the settings.
    pub(super) fn sync_hotkeys(&mut self) {
        let mut held: Vec<(HotkeyHolder, HotkeyChord)> = self
            .hives
            .hotkeys
            .iter()
            .map(|hotkey| (HotkeyHolder::Numbered(hotkey.usage.clone()), hotkey.chord))
            .collect();
        if let Some(registration) = &self.hotkey {
            held.push((HotkeyHolder::Start, registration.chord()));
        }
        let mut wanted: Vec<(HotkeyHolder, HotkeyChord)> = self
            .wanted_hive_hotkeys()
            .into_iter()
            .map(|(usage, chord)| (HotkeyHolder::Numbered(usage), chord))
            .collect();
        if let HotkeySetting::Chord(chord) = self.settings.effective.start_hotkey {
            wanted.push((HotkeyHolder::Start, chord));
        }
        let mut released_start = None;
        for holder in releases(&held, &wanted) {
            match holder {
                HotkeyHolder::Start => {
                    released_start = self.hotkey.take().map(|registration| registration.chord());
                }
                HotkeyHolder::Numbered(usage) => {
                    self.hives.hotkeys.retain(|hotkey| hotkey.usage != usage);
                }
            }
        }
        self.sync_start_hotkey(released_start);
        self.sync_hive_hotkeys();
        self.sync_print_screen_key();
        // The exclusion list the settings resolve to feeds the hook too.
        self.sync_win_key_hook();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HotkeyHolder, RetryStep, releases, retry_step};
    use std::time::Duration;

    #[test]
    fn a_failed_registration_is_tried_again_after_1_s_then_2_s_more() {
        assert_eq!(
            retry_step(0, true),
            RetryStep::Again(Duration::from_secs(1))
        );
        assert_eq!(
            retry_step(1, true),
            RetryStep::Again(Duration::from_secs(2))
        );
        assert_eq!(retry_step(1, false), RetryStep::Done);
        assert_eq!(retry_step(0, false), RetryStep::Done);
    }

    #[test]
    fn one_that_keeps_failing_is_reported_once_after_the_last_try() {
        let steps: Vec<RetryStep> = (0..3).map(|done| retry_step(done, true)).collect();
        let reports = steps
            .iter()
            .filter(|step| **step == RetryStep::Report)
            .count();
        assert_eq!(reports, 1);
        assert_eq!(steps.last(), Some(&RetryStep::Report));
    }
    use crate::app::state::hive_state::HotkeyUse;
    use crate::config::{HotkeyChord, HotkeyKey};

    fn chord(key: HotkeyKey) -> HotkeyChord {
        HotkeyChord {
            control: true,
            alt: false,
            shift: true,
            key,
        }
    }

    #[test]
    fn a_chord_moving_into_start_is_let_go_by_put_back_first() {
        let space = chord(HotkeyKey::Space);
        let nine = chord(HotkeyKey::Function(9));
        let put_back = HotkeyHolder::Numbered(HotkeyUse::PutBack);
        let held = [(HotkeyHolder::Start, space), (put_back.clone(), nine)];
        let wanted = [(HotkeyHolder::Start, nine)];
        assert_eq!(releases(&held, &wanted), [HotkeyHolder::Start, put_back]);
    }

    #[test]
    fn a_chord_moving_out_of_start_is_let_go_by_start_first() {
        let space = chord(HotkeyKey::Space);
        let nine = chord(HotkeyKey::Function(9));
        let put_back = HotkeyHolder::Numbered(HotkeyUse::PutBack);
        let held = [(HotkeyHolder::Start, space), (put_back.clone(), nine)];
        let wanted = [(put_back.clone(), space)];
        assert_eq!(releases(&held, &wanted), [HotkeyHolder::Start, put_back]);
        let unchanged = [(HotkeyHolder::Start, space)];
        assert!(releases(&unchanged, &unchanged).is_empty());
    }
}
