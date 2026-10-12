//! The quick settings and media panels in the status window: opened from the
//! status cluster and the media controls' title area, fed from the snapshot
//! held, and fed again whenever a worker changes it. The media row of quick
//! settings shows the media panel in the same window, keeping the focus. The
//! radios are listed again at each open, so a radio plugged in since shows. The
//! mixer is read only while quick settings shows it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::StatusKind;
use super::network_worker::NetworkCommand;
use crate::app::status::SoundCommand;
use crate::platform::{ForeignWindow, WindowHandle};
use crate::ui::{MediaPanel, QuickSettingsPanel, StartAnchor, StatusPanel};

impl AppState {
    /// Open quick settings from the status cluster of `bar`.
    pub(in crate::app::state) fn open_quick_settings(
        &mut self,
        bar: WindowHandle,
        anchor: StartAnchor,
        return_to: Option<ForeignWindow>,
        in_place: bool,
    ) {
        let style = self.settings.effective.look.start_style;
        let panel = QuickSettingsPanel::new(self.quick_settings_feed(), self.catalog(), style);
        // An adapter plugged in since the radios were last listed gets its tile.
        self.send_network(NetworkCommand::Refresh);
        let panel = StatusPanel::QuickSettings(Box::new(panel));
        self.show_status_panel((bar, StatusKind::QuickSettings), panel, anchor, return_to, in_place);
    }

    /// Open the media panel from the media controls of `bar`.
    pub(in crate::app::state) fn open_media_panel(
        &mut self,
        bar: WindowHandle,
        anchor: StartAnchor,
        return_to: Option<ForeignWindow>,
        in_place: bool,
    ) {
        let style = self.settings.effective.look.start_style;
        let panel = MediaPanel::new(self.media_feed(), self.catalog(), style, Instant::now());
        self.show_status_panel((bar, StatusKind::Media), StatusPanel::Media(panel), anchor, return_to, in_place);
    }

    /// Show the media panel in place of quick settings, in the same window.
    pub(super) fn switch_to_media_panel(&mut self) {
        let (Some((bar, _)), Some(anchor)) = (self.status_flyout.opened_for, self.status_flyout.anchor) else {
            return;
        };
        self.close_mixer();
        self.open_media_panel(bar, anchor, None, true);
    }

    /// Open the mixer, or close it.
    pub(super) fn set_mixer(&mut self, open: bool) {
        self.status.mixer_wanted = open;
        self.send_sound(SoundCommand::Mixer(open));
    }

    /// Stop reading the mixer, when it is read.
    pub(super) fn close_mixer(&mut self) {
        if self.status.mixer_wanted {
            self.set_mixer(false);
        }
    }

    /// The status window closed: nothing reads the mixer for it any more.
    pub(in crate::app::state) fn status_panel_closed(&mut self) {
        self.close_mixer();
    }
}
