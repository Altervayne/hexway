//! What a trigger does before it grabs. It is refused while Hexway quits
//! once a recording's file is saved, saying so on the run chip; while another
//! program's screen tool shows, on the error stream only, as a second tool's
//! hotkey is ignored in one program; while the
//! render device is lost or the displays are settling, saying so on the
//! error stream only; and over an app in exclusive fullscreen, where no top-most
//! window may show over it: the run chip says why on a bar of another
//! screen, or with no bar in another screen's corner, and on a desk of one
//! screen only the error stream says it. Hexpick's keys are read again, and
//! the tools follow them. Then Hexway's passing surfaces hide at once, with
//! no fade that could land in the frame.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_parts::notice_part;
use super::snap_delay::DelayEvent;
use super::snap_start::{read_snap_start, with_state_kept};
use super::{PickStart, RulerStart};
use crate::platform::{
    Monitor, active_monitor, enumerate_monitors, exclusive_fullscreen_read, other_overlay_shows,
};
use crate::ui::copy::{NOT_OVER_FULLSCREEN, Phrase, RECORD_QUITTING};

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

/// Read the shell's fullscreen state for a trigger and say, on the error
/// stream only, what it read and what the trigger does with it. When the
/// shell does not answer in time, a window in front that may be such an app
/// is taken for one.
fn read_over_fullscreen(takes_whole: bool) -> OverFullscreen {
    let (exclusive, state) = exclusive_fullscreen_read();
    let outcome = over_fullscreen(exclusive, takes_whole);
    eprintln!(
        "hexway: at the trigger the shell said {state}, exclusive fullscreen read {exclusive}, so the screen tool is set to {outcome:?}"
    );
    outcome
}

/// With no bar, the screen whose corner says why nothing opened over the
/// fullscreen app on the screen named `front`: the first other one.
pub(super) fn screen_beside<'a>(front: &str, monitors: &'a [Monitor]) -> Option<&'a Monitor> {
    monitors.iter().find(|monitor| !monitor.device_name.eq_ignore_ascii_case(front))
}

impl AppState {
    /// What the trigger does with an app in exclusive fullscreen, `None` when
    /// it stops here, before anything hides. A tool that `takes_fullscreen`
    /// takes that screen whole instead of being refused. The shell is asked
    /// once, last.
    pub(super) fn trigger_outcome(&mut self, takes_fullscreen: bool) -> Option<OverFullscreen> {
        if self.screen_tool.quitting() {
            eprintln!("hexway: Hexway is quitting once a recording's file is saved, so the screen tool stays closed");
            self.say_screen_tool_line(Phrase::new(RECORD_QUITTING));
            return None;
        }
        if other_overlay_shows() {
            eprintln!("hexway: another program's screen tool shows, so the screen tool stays closed");
            return None;
        }
        if self.render_device_lost {
            eprintln!("hexway: the render device is being rebuilt, so the screen tool stays closed");
            return None;
        }
        if self.topology_settling {
            eprintln!("hexway: the screens are still settling, so the screen tool stays closed");
            return None;
        }
        let outcome = read_over_fullscreen(takes_fullscreen);
        if outcome == OverFullscreen::Refuse {
            eprintln!("hexway: an app runs in exclusive fullscreen, so the screen tool stays closed");
            self.say_beside_fullscreen();
            return None;
        }
        Some(outcome)
    }

    /// Say that nothing opens over a fullscreen app, on the run chip of a bar
    /// on a screen other than the app's; with no bar at all, in the corner of
    /// another screen. With none, only the error stream says it.
    pub(super) fn say_beside_fullscreen(&mut self) {
        let Some(front) = active_monitor().map(|monitor| monitor.device_name) else {
            return;
        };
        if self.bars.is_empty() {
            let monitors = enumerate_monitors().unwrap_or_default();
            let Some(other) = screen_beside(&front, &monitors) else {
                return;
            };
            self.runs.chip.screen = Some(other.clone());
            return self.say_screen_tool_line(Phrase::new(NOT_OVER_FULLSCREEN));
        }
        let elsewhere = self.bars.iter().position(|bar| !bar.monitor_device_name.eq_ignore_ascii_case(&front));
        let Some(bar) = elsewhere.map(|index| self.bars[notice_part(&self.bars, index)].handle) else {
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

    /// Take Hexsnap's settings from its side file, read again from the disk
    /// first, and its state file again: at its trigger, whenever the
    /// settings change, and whenever Hexsnap's file is read for Print
    /// Screen. A changed hotkey is registered anew.
    pub(in crate::app::state) fn refresh_snap_start(&mut self) {
        let settings = self.live_hexsnap_settings();
        let tool = &self.screen_tool;
        let start = with_state_kept(read_snap_start(&settings), &tool.snap, tool.snap_state_writes);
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
    /// card, the Settings converter's tip, the hives' outlines, the volume chip, the tray's banners and
    /// Hexsnap's chip, whose delay stops with it; every exit under way ends
    /// now, a ring with a button still down on it staying unseen until it is up. The run chip and the notices by the bars hide and keep what they
    /// say, until the session ends.
    pub(in crate::app::state) fn hide_transients_now(&mut self) {
        if self.start.visible {
            self.hide_start_now();
        }
        self.on_delay(DelayEvent::OtherTool);
        self.hide_snap_chip();
        self.close_flyout(false);
        self.close_status_flyout(false);
        self.close_shelf_card(true);
        self.end_key_stop(true);
        self.drop_hover_card();
        self.drop_converter_tip();
        self.hives.outlines.clear();
        self.drop_volume_chip();
        self.close_all_banners();
        self.close_ring();
        self.finish_exits_for_picture();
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
    use super::{OverFullscreen, over_fullscreen, screen_beside};
    use crate::platform::{Monitor, ScreenRectangle};

    fn monitor(name: &str, left: i32) -> Monitor {
        let bounds = ScreenRectangle { left, top: 0, right: left + 1920, bottom: 1080 };
        Monitor { device_name: name.to_owned(), bounds, work_area: bounds, is_primary: left == 0, dpi: 96 }
    }

    #[test]
    fn with_no_bar_the_refusal_shows_on_the_first_other_screen_and_on_one_screen_nowhere() {
        let two = [monitor(r"\\.\DISPLAY1", 0), monitor(r"\\.\DISPLAY2", 1920)];
        let beside = screen_beside(r"\\.\display1", &two).map(|monitor| monitor.device_name.as_str());
        assert_eq!(beside, Some(r"\\.\DISPLAY2"), "never the fullscreen app's own screen");
        assert_eq!(screen_beside(r"\\.\DISPLAY2", &two).map(|monitor| monitor.bounds.left), Some(0));
        assert!(screen_beside(r"\\.\DISPLAY1", &two[..1]).is_none(), "one screen: the error stream only");
    }

    #[test]
    fn hexsnap_takes_a_fullscreen_app_s_screen_whole_where_the_other_tools_are_refused() {
        assert_eq!(over_fullscreen(true, true), OverFullscreen::TakeWhole, "Hexsnap");
        assert_eq!(over_fullscreen(true, false), OverFullscreen::Refuse, "Hexspan and Hexpick");
        assert_eq!(over_fullscreen(false, true), OverFullscreen::Open);
        assert_eq!(over_fullscreen(false, false), OverFullscreen::Open);
    }
}
