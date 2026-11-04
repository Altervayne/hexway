//! What a trigger does before it grabs. It is refused while the render
//! device is lost or the displays are settling, saying so on the error
//! stream only, and over an app in exclusive fullscreen, where no top-most
//! window may show over it: the run chip says why on a bar of another
//! screen, and on a desk of one screen nothing shows. Hexpick's ruler keys
//! are read again. Then Hexway's passing surfaces hide at once, with no fade
//! that could land in the frame.

// -- Crate Imports --
use super::super::AppState;
use super::RulerStart;
use crate::platform::{active_monitor, exclusive_fullscreen_now};
use crate::ui::copy::{NOT_OVER_FULLSCREEN, Phrase};

impl AppState {
    /// Whether the trigger stops here, before anything hides.
    pub(super) fn trigger_refused(&mut self) -> bool {
        if self.render_device_lost {
            eprintln!("hexway: the render device is being rebuilt, so Hexspan stays closed");
            return true;
        }
        if self.topology_settling {
            eprintln!("hexway: the screens are still settling, so Hexspan stays closed");
            return true;
        }
        if exclusive_fullscreen_now() {
            eprintln!("hexway: an app runs in exclusive fullscreen, so Hexspan stays closed");
            self.say_beside_fullscreen();
            return true;
        }
        false
    }

    /// Say that nothing opens over a fullscreen app, on the run chip of a bar
    /// on a screen other than the app's; with none, nothing shows.
    fn say_beside_fullscreen(&mut self) {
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

    /// Read Hexpick's ruler keys again, as a session starts: its mode, unit
    /// and snapping open it, and a changed hotkey is registered anew.
    pub(super) fn read_ruler_settings(&mut self) {
        let read = RulerStart::read();
        let hotkey_changed = std::mem::replace(&mut self.screen_tool.ruler, read).hotkey != read.hotkey;
        if hotkey_changed {
            self.sync_hive_hotkeys();
        }
    }

    /// Hide Hexway's passing surfaces at once, with no fade: Start, the
    /// window list's surface with its previews, the status window, a hover
    /// card, the hives' outlines, the volume chip and the tray's banners;
    /// every exit under way ends now. The run chip and the notices by the
    /// bars hide and keep what they say, until the session ends.
    pub(in crate::app::state) fn hide_transients_now(&mut self) {
        if self.start.visible {
            self.hide_start_now();
        }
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
