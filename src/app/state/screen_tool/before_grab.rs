//! What a trigger does before it grabs. It is refused while the render
//! device is lost or the displays are settling, saying so on the error
//! stream only, and over an app in exclusive fullscreen, where no top-most
//! window may show over it: the run chip says why on a bar of another
//! screen, and on a desk of one screen nothing shows. Hexpick's keys
//! are read again, and the tools follow them. Then Hexway's passing surfaces hide at once, with no fade
//! that could land in the frame.

// -- Crate Imports --
use super::super::AppState;
use super::snap_delay::DelayEvent;
use super::snap_start::{read_snap_start, with_state_kept};
use super::{PickStart, RulerStart};
use crate::platform::{active_monitor, exclusive_fullscreen_now};
use crate::ui::copy::{NOT_OVER_FULLSCREEN, Phrase};

/// What a trigger does with what is in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OverFullscreen {
    /// No app in exclusive fullscreen: the overlays open.
    Open,
    Refuse,
    /// The app's screen is taken whole, with no overlay.
    TakeWhole,
}

/// What a trigger does when an app in exclusive fullscreen is `exclusive`ly
/// in front, for a tool that `takes_whole` screens or not.
pub(super) fn over_fullscreen(exclusive: bool, takes_whole: bool) -> OverFullscreen {
    match (exclusive, takes_whole) {
        (false, _) => OverFullscreen::Open,
        (true, false) => OverFullscreen::Refuse,
        (true, true) => OverFullscreen::TakeWhole,
    }
}

impl AppState {
    /// Whether the trigger stops here, before anything hides. A tool that
    /// `takes_fullscreen` takes that screen whole instead of being refused.
    pub(super) fn trigger_refused(&mut self, takes_fullscreen: bool) -> bool {
        if self.render_device_lost {
            eprintln!("hexway: the render device is being rebuilt, so the screen tool stays closed");
            return true;
        }
        if self.topology_settling {
            eprintln!("hexway: the screens are still settling, so the screen tool stays closed");
            return true;
        }
        if over_fullscreen(exclusive_fullscreen_now(), takes_fullscreen) == OverFullscreen::Refuse {
            eprintln!("hexway: an app runs in exclusive fullscreen, so the screen tool stays closed");
            self.say_beside_fullscreen();
            return true;
        }
        false
    }

    /// Say that nothing opens over a fullscreen app, on the run chip of a bar
    /// on a screen other than the app's; with none, nothing shows.
    pub(super) fn say_beside_fullscreen(&mut self) {
        let Some(front) = active_monitor().map(|monitor| monitor.device_name) else {
            return;
        };
        let elsewhere = self.bars.iter().find(|bar| !bar.monitor_device_name.eq_ignore_ascii_case(&front));
        let Some(bar) = elsewhere.map(|bar| bar.handle) else {
            return;
        };
        let started_from = self.runs.started_from.replace(bar);
        self.say_screen_tool_line(Phrase::new(NOT_OVER_FULLSCREEN));
        self.runs.started_from = started_from;
    }

    /// Read Hexpick's keys again, as a session starts: a hand edit of its
    /// file since is taken in, then the tools follow the store.
    pub(super) fn read_tool_settings(&mut self) {
        self.refresh_hexpick_from_disk();
        self.apply_hexpick_settings();
    }

    /// Read Hexsnap's two files again: at its trigger, and whenever
    /// Hexsnap's file is read for Print Screen. A changed hotkey is
    /// registered anew.
    pub(in crate::app::state) fn refresh_snap_start(&mut self, say_faults: bool) {
        let tool = &self.screen_tool;
        let start = with_state_kept(read_snap_start(say_faults), &tool.snap, tool.snap_state_writes);
        if std::mem::replace(&mut self.screen_tool.snap, start).hotkey != self.screen_tool.snap.hotkey {
            self.sync_hive_hotkeys();
        }
    }

    /// Open the tools as Hexpick's keys set them: the ruler's mode, unit and
    /// snapping and the picker's format, zoom and sample, and a changed
    /// hotkey is registered anew.
    pub(in crate::app::state) fn apply_hexpick_settings(&mut self) {
        let settings = self.hexpick_settings();
        let (ruler, picker) = (RulerStart::from_settings(settings), PickStart::from_settings(settings));
        let ruler_changed = std::mem::replace(&mut self.screen_tool.ruler, ruler).hotkey != ruler.hotkey;
        let picker_changed = std::mem::replace(&mut self.screen_tool.picker, picker).hotkey != picker.hotkey;
        if ruler_changed || picker_changed {
            self.sync_hive_hotkeys();
        }
    }

    /// Hide Hexway's passing surfaces at once, with no fade: Start, the
    /// window list's surface with its previews, the status window, a hover
    /// card, the hives' outlines, the volume chip, the tray's banners and
    /// Hexsnap's chip, whose delay stops with it; every exit under way ends
    /// now. The run chip and the notices by the bars hide and keep what they
    /// say, until the session ends.
    pub(in crate::app::state) fn hide_transients_now(&mut self) {
        if self.start.visible {
            self.hide_start_now();
        }
        self.on_delay(DelayEvent::OtherTool);
        self.hide_snap_chip();
        self.close_flyout(false);
        self.close_status_flyout(false);
        self.drop_hover_card();
        self.hives.outlines.clear();
        self.drop_volume_chip();
        self.close_all_banners();
        self.finish_all_exits();
        if self.runs.chip.shown {
            self.runs.chip.window.hide();
        }
        self.show_notices(false);
        self.screen_tool.chips_hidden = true;
    }

    /// The session is over: the run chip and the notices show again where
    /// they still have something to say.
    pub(super) fn show_hidden_chips(&mut self) {
        if !std::mem::take(&mut self.screen_tool.chips_hidden) {
            return;
        }
        if self.runs.chip.shown {
            self.runs.chip.window.show();
        }
        self.show_notices(true);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OverFullscreen, over_fullscreen};

    #[test]
    fn hexsnap_takes_a_fullscreen_app_s_screen_whole_where_the_other_tools_are_refused() {
        assert_eq!(over_fullscreen(true, true), OverFullscreen::TakeWhole, "Hexsnap");
        assert_eq!(over_fullscreen(true, false), OverFullscreen::Refuse, "Hexspan and Hexpick");
        assert_eq!(over_fullscreen(false, true), OverFullscreen::Open);
        assert_eq!(over_fullscreen(false, false), OverFullscreen::Open);
    }
}
