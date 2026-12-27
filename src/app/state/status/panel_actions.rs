//! What a status panel asks of the application: a level, a mute or the
//! mixer for the sound worker, a transport command for the media worker, a
//! radio turned on or off or Bluetooth kept off, one of Windows' own pages
//! (sound, a radio's, Wi-Fi's list, Airplane mode, energy saver, the power
//! mode, Do not disturb, Night light), Hexway's own settings on a page, the
//! media panel in place of quick settings, the player's window brought
//! forward, or an entry of the History panel opened, shown in its folder,
//! copied or starred, or an item of the clipboard history pasted or acted on. Windows'
//! pages open through the launcher, so a slow Settings never holds the bar.

// -- Crate Imports --
use super::super::AppState;
use crate::app::status::{SoundCommand, player_matches};
use crate::app::windows::identity::program_path;
use crate::platform::{LaunchRequest, MediaAction};
use crate::ui::{MediaPanelCommand, Page, PanelAction, RadioName, WindowsPage};

/// Windows' own sound settings and per-app volume pages.
pub(super) const SOUND_SETTINGS_PAGE: &str = "ms-settings:sound";
pub(super) const APPS_VOLUME_PAGE: &str = "ms-settings:apps-volume";

/// 100 ns ticks per millisecond, the unit a seek is sent in.
const TICKS_PER_MILLISECOND: i64 = 10_000;

impl AppState {
    /// Do what a status panel asked.
    pub(super) fn run_panel_action(&mut self, action: PanelAction) {
        match action {
            PanelAction::OpenCalendarSettings => self.open_settings_on(Page::Calendar),
            PanelAction::OpenQuickSettingsSettings => self.open_settings_on(Page::QuickSettings),
            PanelAction::SetVolume(level) => self.send_sound(SoundCommand::SetLevel(level)),
            PanelAction::SetMuted(muted) => self.send_sound(SoundCommand::SetMuted(muted)),
            PanelAction::VolumeNotches(notches) => {
                self.wheel_volume(notches);
            }
            PanelAction::SetSessionVolume { key, level } => self.send_sound(SoundCommand::SetSessionLevel(key, level)),
            PanelAction::SetSessionMuted { key, muted } => self.send_sound(SoundCommand::SetSessionMuted(key, muted)),
            PanelAction::Mixer(open) => self.set_mixer(open),
            PanelAction::OpenSoundSettings => self.request_launch("Sound settings", LaunchRequest::open(SOUND_SETTINGS_PAGE)),
            PanelAction::ShowMedia => self.switch_to_media_panel(),
            PanelAction::Media { token, command } => {
                let action = match command {
                    MediaPanelCommand::TogglePlayPause => MediaAction::TogglePlayPause,
                    MediaPanelCommand::Next => MediaAction::Next,
                    MediaPanelCommand::Previous => MediaAction::Previous,
                    MediaPanelCommand::Seek(milliseconds) => {
                        let start = self.status.shown.media.session(token).map_or(0, |session| session.start_ticks);
                        let offset = i64::try_from(milliseconds).unwrap_or(i64::MAX / TICKS_PER_MILLISECOND);
                        MediaAction::Seek(start.saturating_add(offset.saturating_mul(TICKS_PER_MILLISECOND)))
                    }
                };
                self.send_media(token, action);
            }
            PanelAction::GoToPlayer(token) => self.go_to_player(token),
            PanelAction::ToggleRadio(name) => self.toggle_radio(name),
            PanelAction::KeepBluetoothOff => self.keep_bluetooth_off(),
            PanelAction::ToggleQuiet => self.toggle_quiet(),
            PanelAction::ToggleFocus => self.toggle_focus(),
            PanelAction::OpenWindowsPage(page) => {
                let page = windows_page(page);
                self.request_launch(page, LaunchRequest::open(page));
            }
            PanelAction::TrayGesture { id, gesture } => self.on_tray_face_gesture(id, gesture),
            PanelAction::OpenTraySettings => self.open_tray_settings(),
            PanelAction::OpenHistoryEntry(key) => self.open_history_entry(key),
            PanelAction::ShowHistoryEntry(key) => self.show_history_entry(key),
            PanelAction::EditHistoryEntry(key) => self.edit_history_entry(key),
            PanelAction::CopyHistoryEntry(key) => self.copy_history_entry(key),
            PanelAction::CopyHistoryFile(key) => self.copy_history_file(key),
            PanelAction::StarHistoryEntry(key) => self.star_history_entry(key),
            PanelAction::OpenHistoryWindow => self.open_modules_history(),
            PanelAction::PasteHistoryItem { id, plain } => self.paste_from_board(id, plain),
            PanelAction::StartKeeping { win_v } => self.start_keeping(win_v),
            PanelAction::Board(act) => self.run_board_act(act),
        }
    }

    /// Bring forward the window of the session `token`'s player, when one is
    /// on the bar.
    pub(super) fn go_to_player(&mut self, token: u64) {
        let Some(session) = self.status.shown.media.session(token) else {
            return;
        };
        let app_id = session.app_id.as_str().to_owned();
        let found = self.windows.model.entries().iter().find(|entry| {
            let window_app = entry.identity.as_ref().and_then(|identity| identity.app_user_model_id.as_deref());
            self.switchable(entry) && player_matches(&app_id, window_app, program_path(entry))
        });
        if let Some(bits) = found.map(|entry| entry.bits()) {
            self.activate_window(bits, None);
        }
    }
}

/// The address of Windows' page `page`, which also names its launch in the
/// error stream.
pub(super) fn windows_page(page: WindowsPage) -> &'static str {
    match page {
        WindowsPage::WifiList => "ms-availablenetworks:",
        WindowsPage::RadioSettings(RadioName::WiFi) => "ms-settings:network-wifi",
        WindowsPage::RadioSettings(RadioName::Bluetooth) => "ms-settings:bluetooth",
        WindowsPage::Airplane => "ms-settings:network-airplanemode",
        WindowsPage::EnergySaver => "ms-settings:batterysaver",
        WindowsPage::PowerMode => "ms-settings:powersleep",
        WindowsPage::DoNotDisturb => "ms-settings:notifications",
        WindowsPage::NightLight => "ms-settings:nightlight",
    }
}
