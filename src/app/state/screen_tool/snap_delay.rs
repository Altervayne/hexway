//! Hexsnap's trigger and its delay. The hotkey, the Snip item, Start and
//! Print Screen open Hexsnap, close it while it is open, and stop a delay
//! that counts down. A delay counts on the chip, one whole second at a time;
//! at zero the chip goes at once and a fresh grab reopens the same kind,
//! mode and delay. The hotkey, the chip's close, another screen tool opening
//! and a change of screens cancel it; Esc never does, since the chip never
//! has the keyboard. Text read while the countdown holds the chip shows once
//! it lets go. What touches a delay is decided in `DelayRun::step`,
//! pure; what the chip's actions do is here too, Windows' language settings
//! among them.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::start_runs::folder_request;
use super::super::timers::SNAP_CHIP_TIMER;
use super::active_tool::ToolKind;
use crate::platform::{LaunchRequest, ScreenRectangle};
use crate::screen_tools::{Countdown, SnapKind, SnapMode};
use crate::ui::copy::{SNAP_CAPTURING_IN, SNAP_SCREENS_CHANGED};
use crate::ui::{ChipAction, ChipFace, NoteMark};

/// Windows' language settings, where a text recognition language is added.
const LANGUAGE_SETTINGS_PAGE: &str = "ms-settings:regionlanguage";

/// What a fresh grab after a delay opens in: the kind, the mode and the
/// delay the bar shows.
pub(super) type Reopen = (SnapKind, SnapMode, u8);

/// A delay counting down: when it ends, what it reopens, and the screen its
/// chip shows on.
pub(super) struct DelayRun {
    countdown: Countdown,
    reopen: Reopen,
    screen: ScreenRectangle,
}

/// What touches a delay that counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DelayEvent {
    /// Hexsnap's hotkey, its Snip item or Print Screen.
    Hotkey,
    ChipClose,
    /// Another screen tool opens.
    OtherTool,
    ScreensChanged,
    /// The chip's timer woke at `Instant`.
    Tick(Instant),
}

/// What the delay asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DelayStep {
    /// It stops, and its chip goes.
    Cancel,
    /// It stops, and the chip says the screens changed.
    CancelForScreens(ScreenRectangle),
    /// The chip says the seconds left; the timer wakes after `wake`.
    Show { seconds: u32, wake: Duration },
    /// It has run: a fresh grab opens as `Reopen` says.
    Fire(Reopen),
}

impl DelayRun {
    pub(super) fn new(seconds: u8, (kind, mode): (SnapKind, SnapMode), screen: ScreenRectangle, now: Instant) -> DelayRun {
        DelayRun { countdown: Countdown::new(seconds, now), reopen: (kind, mode, seconds), screen }
    }

    /// What `event` asks of this delay.
    pub(super) fn step(&self, event: DelayEvent) -> DelayStep {
        match event {
            DelayEvent::Hotkey | DelayEvent::ChipClose | DelayEvent::OtherTool => DelayStep::Cancel,
            DelayEvent::ScreensChanged => DelayStep::CancelForScreens(self.screen),
            DelayEvent::Tick(now) if self.countdown.done(now) => DelayStep::Fire(self.reopen),
            DelayEvent::Tick(now) => {
                DelayStep::Show { seconds: self.countdown.seconds_left(now), wake: self.countdown.next_wake(now) }
            }
        }
    }
}

impl AppState {
    /// Hexsnap's hotkey, its Snip item, its Start entries and Print Screen.
    pub(in crate::app::state) fn toggle_snap(&mut self) {
        if self.screen_tool.snap_delay.is_some() {
            return self.on_delay(DelayEvent::Hotkey);
        }
        self.open_snap(None);
    }

    /// Open Hexsnap, in `reopen`'s kind, mode and delay when a delay asks:
    /// the grab carries them until its session opens.
    fn open_snap(&mut self, reopen: Option<Reopen>) {
        self.screen_tool.snap_reopen = reopen;
        self.toggle_tool(ToolKind::Snap);
        // A trigger refused before its grab leaves nothing for the next one.
        self.screen_tool.snap_reopen = None;
    }

    /// Count `seconds` down on the chip by `screen`, then open in `kind`
    /// and `mode`.
    pub(super) fn start_snap_delay(&mut self, seconds: u8, last: (SnapKind, SnapMode), screen: ScreenRectangle) {
        self.screen_tool.snap_delay = Some(DelayRun::new(seconds, last, screen, Instant::now()));
        self.hide_snap_chip();
        self.on_delay(DelayEvent::Tick(Instant::now()));
    }

    /// Do what `event` asks of a delay that counts; with none, nothing.
    pub(super) fn on_delay(&mut self, event: DelayEvent) {
        let Some(step) = self.screen_tool.snap_delay.as_ref().map(|run| run.step(event)) else {
            return;
        };
        match step {
            DelayStep::Show { seconds, wake } => self.show_delay_chip(seconds, wake),
            DelayStep::Cancel => {
                self.screen_tool.snap_delay = None;
                self.hide_snap_chip();
                self.show_parked_text();
            }
            DelayStep::CancelForScreens(screen) => {
                self.screen_tool.snap_delay = None;
                self.say_snap_screens_changed(Some(screen));
                self.show_parked_text();
            }
            DelayStep::Fire(reopen) => {
                self.screen_tool.snap_delay = None;
                self.hide_snap_chip();
                self.open_snap(Some(reopen));
            }
        }
    }

    /// Say on the chip by `screen` that the screens changed, so the capture
    /// was cancelled; the chip goes to a screen that is still there.
    pub(super) fn say_snap_screens_changed(&mut self, screen: Option<ScreenRectangle>) {
        self.hide_snap_chip();
        let text = self.catalog().text(SNAP_SCREENS_CHANGED).to_owned();
        if let Some(screen) = screen {
            self.show_snap_chip(ChipFace::Line { mark: NoteMark::None, text, action: None }, screen, false);
        }
    }

    /// The delay's chip, saying the `seconds` left, waking after `wake`.
    fn show_delay_chip(&mut self, seconds: u32, wake: Duration) {
        let Some(screen) = self.screen_tool.snap_delay.as_ref().map(|run| run.screen) else {
            return;
        };
        let text = self.catalog().fill(SNAP_CAPTURING_IN, [&seconds.to_string()]);
        self.show_snap_chip(ChipFace::Line { mark: NoteMark::Clock, text, action: None }, screen, true);
        if let Err(error) = self.host.handle().start_interval_timer(SNAP_CHIP_TIMER, wake.max(Duration::from_millis(1))) {
            eprintln!("hexway: the delay has no timer ({error}), so it is cancelled");
            self.on_delay(DelayEvent::ChipClose);
        }
    }

    /// What a click on the chip chose.
    pub(super) fn on_snap_chip_action(&mut self, action: ChipAction) {
        let path = self.screen_tool.snap_chip.kept.as_ref().and_then(super::snap_chip::KeptCapture::path);
        match (action, path) {
            (ChipAction::Close, _) if self.screen_tool.snap_delay.is_some() => self.on_delay(DelayEvent::ChipClose),
            (ChipAction::Close, _) => self.hide_snap_chip(),
            (ChipAction::Open, Some(path)) => {
                self.request_launch("the capture", LaunchRequest::open(path.to_string_lossy().into_owned()));
            }
            (ChipAction::ShowInFolder, Some(path)) => {
                self.request_launch("the capture's folder", folder_request(path.to_string_lossy().into_owned()));
            }
            (ChipAction::ChooseFolder, _) => self.choose_capture_folder(),
            (ChipAction::LanguageSettings, _) => {
                self.hide_snap_chip();
                self.request_launch("Windows' language settings", LaunchRequest::open(LANGUAGE_SETTINGS_PAGE));
            }
            (ChipAction::CopyText, _) => self.copy_kept_text(),
            (ChipAction::Open | ChipAction::ShowInFolder, None) => {}
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DelayEvent, DelayRun, DelayStep};
    use crate::platform::ScreenRectangle;
    use crate::screen_tools::{SnapKind, SnapMode};
    use std::time::{Duration, Instant};

    const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn run(now: Instant) -> DelayRun {
        DelayRun::new(3, (SnapKind::Photo, SnapMode::Window), SCREEN, now)
    }

    #[test]
    fn the_hotkey_the_chip_s_close_and_another_tool_cancel_a_delay_and_the_screens_say_so() {
        let run = run(Instant::now());
        assert_eq!(run.step(DelayEvent::Hotkey), DelayStep::Cancel, "the hotkey stops it");
        assert_eq!(run.step(DelayEvent::ChipClose), DelayStep::Cancel, "the chip's close stops it");
        assert_eq!(run.step(DelayEvent::OtherTool), DelayStep::Cancel, "another screen tool stops it");
        assert_eq!(run.step(DelayEvent::ScreensChanged), DelayStep::CancelForScreens(SCREEN));
    }

    #[test]
    fn a_tick_counts_down_and_the_last_one_reopens_in_the_same_kind_mode_and_delay() {
        let start = Instant::now();
        let run = run(start);
        let at = |millis: u64| DelayEvent::Tick(start + Duration::from_millis(millis));
        assert_eq!(run.step(at(0)), DelayStep::Show { seconds: 3, wake: Duration::from_secs(1) });
        assert_eq!(run.step(at(1000)), DelayStep::Show { seconds: 2, wake: Duration::from_secs(1) });
        assert_eq!(run.step(at(2500)), DelayStep::Show { seconds: 1, wake: Duration::from_millis(500) });
        assert_eq!(run.step(at(3000)), DelayStep::Fire((SnapKind::Photo, SnapMode::Window, 3)), "at zero, the grab");
        assert_eq!(run.step(at(9000)), DelayStep::Fire((SnapKind::Photo, SnapMode::Window, 3)));
    }
}
