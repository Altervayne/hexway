//! A recording's countdown: the choices the pre-record bar offers (none, 3,
//! 5 and 10 seconds, the still delay's steps, and a value written by hand in
//! Hexsnap's settings as an entry of its own), and the countdown that runs
//! between Record and the recorder's start. It counts as a still's delay
//! does, whole seconds rounded up. Hexsnap's hotkey, its Snip item and the
//! bar's Cancel stop it, and so does a change of screens; Esc never reaches
//! it, since the person's app has the keyboard and an Esc there is theirs.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::delay::{Countdown, DELAYS};

/// The longest countdown, in whole seconds.
pub const LONGEST_COUNTDOWN: u8 = 30;

/// The countdowns the pre-record bar's menu offers, in its order: the
/// delay's steps, then `stored` when it is none of them.
pub fn countdown_choices(stored: u8) -> Vec<u8> {
    let stored = stored.min(LONGEST_COUNTDOWN);
    let mut choices = DELAYS.to_vec();
    if !choices.contains(&stored) {
        choices.push(stored);
    }
    choices
}

/// What touches a countdown that runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownEvent {
    /// Hexsnap's hotkey or its Snip item.
    Hotkey,
    /// The control bar's Cancel.
    Cancel,
    ScreensChanged,
    /// The countdown's timer woke at `Instant`.
    Tick(Instant),
}

/// What the countdown asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownStep {
    /// It stops, and nothing is recorded; `screens` says a change of screens
    /// stopped it.
    Cancel { screens: bool },
    /// The face shows the `seconds` left; the timer wakes after `wake`.
    Show { seconds: u32, wake: Duration },
    /// It has run: the recorder starts.
    Start,
}

/// The countdown between Record and the recorder's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordCountdown {
    countdown: Countdown,
    seconds: u8,
}

impl RecordCountdown {
    /// A countdown of `seconds` from `now`; none runs at once.
    pub fn new(seconds: u8, now: Instant) -> RecordCountdown {
        let seconds = seconds.min(LONGEST_COUNTDOWN);
        RecordCountdown { countdown: Countdown::new(seconds, now), seconds }
    }

    /// Whether it counts at all: a countdown of none shows no face.
    pub fn counts(&self) -> bool {
        self.seconds > 0
    }

    /// The whole seconds left at `now`, rounded up.
    pub fn seconds_left(&self, now: Instant) -> u32 {
        self.countdown.seconds_left(now)
    }

    /// What `event` asks of it.
    pub fn step(&self, event: CountdownEvent) -> CountdownStep {
        match event {
            CountdownEvent::Hotkey | CountdownEvent::Cancel => CountdownStep::Cancel { screens: false },
            CountdownEvent::ScreensChanged => CountdownStep::Cancel { screens: true },
            CountdownEvent::Tick(now) if self.countdown.done(now) => CountdownStep::Start,
            CountdownEvent::Tick(now) => {
                CountdownStep::Show { seconds: self.countdown.seconds_left(now), wake: self.countdown.next_wake(now) }
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CountdownEvent, CountdownStep, RecordCountdown, countdown_choices};
    use std::time::{Duration, Instant};

    #[test]
    fn the_menu_offers_the_delay_s_steps_and_a_hand_written_value_as_its_own_entry() {
        assert_eq!(countdown_choices(3), [0, 3, 5, 10]);
        assert_eq!(countdown_choices(0), [0, 3, 5, 10], "none is a step");
        assert_eq!(countdown_choices(12), [0, 3, 5, 10, 12]);
        assert_eq!(countdown_choices(99), [0, 3, 5, 10, 30], "never past 30 seconds");
    }

    #[test]
    fn the_hotkey_and_the_bar_cancel_it_and_a_change_of_screens_says_so() {
        let countdown = RecordCountdown::new(3, Instant::now());
        assert_eq!(countdown.step(CountdownEvent::Hotkey), CountdownStep::Cancel { screens: false });
        assert_eq!(countdown.step(CountdownEvent::Cancel), CountdownStep::Cancel { screens: false });
        assert_eq!(countdown.step(CountdownEvent::ScreensChanged), CountdownStep::Cancel { screens: true });
    }

    #[test]
    fn it_counts_whole_seconds_down_and_its_end_starts_the_recorder() {
        let start = Instant::now();
        let countdown = RecordCountdown::new(3, start);
        let at = |millis: u64| CountdownEvent::Tick(start + Duration::from_millis(millis));
        assert!(countdown.counts());
        assert_eq!(countdown.step(at(0)), CountdownStep::Show { seconds: 3, wake: Duration::from_secs(1) });
        assert_eq!(countdown.step(at(1500)), CountdownStep::Show { seconds: 2, wake: Duration::from_millis(500) });
        assert_eq!(countdown.step(at(3000)), CountdownStep::Start);
        let none = RecordCountdown::new(0, start);
        assert!(!none.counts(), "no face for none");
        assert_eq!(none.step(at(0)), CountdownStep::Start, "none starts at once");
    }
}
