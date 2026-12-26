//! Recovering the bars' reservations after Explorer restarts. A restarted shell
//! knows no appbar, so every bar registers again and re-asserts its placement.
//! A shell that is not ready yet refuses the registration: one retry follows on
//! a host timer, and a second refusal is reported. A bar that could not be
//! built while the shell was away is built after them.

// -- Crate Imports --
use super::AppState;
use super::timers::{SHELL_RENEWAL_RETRY_DELAY, SHELL_RENEWAL_RETRY_TIMER};
use crate::error::Error;
use crate::platform::BandCause;

// #################
// # Shell restart #
// #################

/// One part of a renewal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Renewal {
    WindowTracking,
    Reservations,
    /// A bar the shell's absence kept from being built.
    OwedBars,
    /// The work area may have moved under the settings window.
    SettingsWindow,
}

/// What a renewal does, in order: after the restart, and again on the retry.
const AFTER_RESTART: [Renewal; 4] = [
    Renewal::WindowTracking,
    Renewal::Reservations,
    Renewal::OwedBars,
    Renewal::SettingsWindow,
];
const ON_RETRY: [Renewal; 3] = [Renewal::Reservations, Renewal::OwedBars, Renewal::SettingsWindow];

impl AppState {
    /// Run `parts` in order. Returns the first refused registration.
    fn renew(&mut self, parts: &[Renewal]) -> Result<(), Error> {
        let mut renewed = Ok(());
        for part in parts {
            match part {
                Renewal::WindowTracking => self.renew_window_tracking(),
                Renewal::Reservations => renewed = self.renew_every_reservation(),
                Renewal::OwedBars => self.pay_owed_reconcile(),
                Renewal::SettingsWindow => self.sync_settings_window(),
            }
        }
        renewed
    }

    /// Renew every bar's reservation, scheduling the one retry if any refused,
    /// and bring each bar back into its band in the z-order.
    pub(super) fn renew_after_shell_restart(&mut self) {
        self.end_key_stop(true);
        self.rehide_after_shell_restart();
        self.bar_retry.begin_again();
        let renewed = self.renew(&AFTER_RESTART);
        self.follow_fullscreen(BandCause::ShellRestarted);
        if renewed.is_ok() {
            return;
        }
        let scheduled = self
            .host
            .handle()
            .start_interval_timer(SHELL_RENEWAL_RETRY_TIMER, SHELL_RENEWAL_RETRY_DELAY);
        if let Err(error) = scheduled {
            eprintln!("hexway: appbar renewal retry could not be scheduled: {error}");
        }
    }

    /// The retry's tick: stop the one-shot timer, renew again, and report a
    /// second refusal.
    pub(super) fn retry_shell_renewal(&mut self) {
        self.host.handle().stop_timer(SHELL_RENEWAL_RETRY_TIMER);
        if let Err(error) = self.renew(&ON_RETRY) {
            eprintln!("hexway: appbar registration after an Explorer restart failed: {error}");
        }
    }

    /// Renew every bar, returning the first refused registration after trying
    /// them all. A bar that is still registered renews as a plain re-assert, so
    /// renewing all of them again on the retry is safe. A surface that fails to
    /// follow is a render failure, not a refusal.
    fn renew_every_reservation(&mut self) -> Result<(), Error> {
        let mut outcome = Ok(());
        for index in 0..self.bars.len() {
            let renewed = self.bars[index].renew();
            self.draw_bar_now(index);
            match renewed {
                Ok(()) => {}
                Err(Error::Render(error)) => self
                    .note_render_failure("surface resize after an Explorer restart failed", &error),
                Err(error) => {
                    if outcome.is_ok() {
                        outcome = Err(error);
                    }
                }
            }
        }
        self.follow_notch();
        outcome
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AFTER_RESTART, ON_RETRY, Renewal};

    #[test]
    fn every_renewal_follows_the_reservations_with_the_settings_window() {
        for parts in [&AFTER_RESTART[..], &ON_RETRY[..]] {
            let reservations = parts.iter().position(|part| *part == Renewal::Reservations);
            let settings = parts
                .iter()
                .position(|part| *part == Renewal::SettingsWindow);
            assert!(
                reservations.is_some() && settings > reservations,
                "{parts:?}"
            );
            let owed = parts.iter().position(|part| *part == Renewal::OwedBars);
            assert!(owed > reservations && owed < settings, "a bar left unbuilt is built then: {parts:?}");
        }
    }
}
