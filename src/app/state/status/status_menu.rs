//! The status elements' own entries in the bar's menu. Over the status
//! cluster: Windows' network settings when the network shows, its sound
//! settings and its volume per app, and its power settings when the battery
//! shows, each opening Windows' own page. Over the media controls: going to
//! the player's window, offered only when one is on the bar, and keeping the
//! player off the bar, which stores its app id (never what it plays) as one
//! step Settings can undo, and lists it there to bring back. Hiding says why
//! it cannot when config.ini sets the hidden players or the most are hidden
//! already, and then does nothing. Over the input language: Windows' language
//! settings.

// -- Crate Imports --
use super::super::AppState;
use super::panel_actions::{APPS_VOLUME_PAGE, SOUND_SETTINGS_PAGE, windows_page};
use crate::app::status::{player_matches, privacy_page};
use crate::app::windows::identity::program_path;
use crate::config::{Edit, MOST_HIDDEN_PLAYERS, SettingKey, StatusIcon};
use crate::platform::{LaunchRequest, WindowHandle};
use crate::ui::copy::{
    GO_TO_PLAYER, HIDDEN_FULL, HIDE_PLAYER, NETWORK_SETTINGS, POWER_SETTINGS, Phrase, SOUND_SETTINGS, UNNAMED_PLAYER,
    VOLUME_MIXER,
};
use crate::ui::settings_copy::{SET_IN_CONFIG, STEP_PLAYER_HIDDEN};
use crate::locale::TextKey;
use crate::ui::{FlyoutRow, IndicatorKind, MenuAction, ModuleKind, WindowsPage};

/// Windows' network and internet page.
const NETWORK_PAGE: &str = "ms-settings:network-status";
const LANGUAGE_SETTINGS: TextKey = TextKey::new("shell.language_settings");

impl AppState {
    /// The rows a status element of `kind` puts first in `bar`'s menu, one
    /// group the bar's own rows follow after a line.
    pub(in crate::app::state) fn status_menu_rows(&self, bar: WindowHandle, kind: Option<ModuleKind>) -> Vec<FlyoutRow> {
        let catalog = self.catalog();
        let row = |action, label: String, separated| FlyoutRow::Action {
            action,
            label,
            note: None,
            separated,
            confirm: None,
            access: None,
        };
        let refused = self.hiding_refused().map(|why| catalog.text(why).to_owned());
        match kind {
            Some(ModuleKind::Indicator(IndicatorKind::Language)) => {
                vec![row(MenuAction::LanguageSettings, catalog.text(LANGUAGE_SETTINGS).to_owned(), false)]
            }
            Some(ModuleKind::QuickSettings) => {
                let icons = self.bars.iter().find(|instance| instance.handle == bar).map(|instance| instance.spec.status_icons);
                let shows = |icon| icons.is_some_and(|icons| icons.contains(icon));
                let mut rows = Vec::new();
                if shows(StatusIcon::Network) {
                    rows.push(row(MenuAction::NetworkSettings, catalog.text(NETWORK_SETTINGS).to_owned(), false));
                }
                rows.push(row(MenuAction::SoundSettings, catalog.text(SOUND_SETTINGS).to_owned(), false));
                rows.push(row(MenuAction::VolumeMixer, catalog.text(VOLUME_MIXER).to_owned(), false));
                if shows(StatusIcon::Battery) {
                    rows.push(row(MenuAction::PowerSettings, catalog.text(POWER_SETTINGS).to_owned(), false));
                }
                rows
            }
            Some(ModuleKind::Bell) => self.bell_menu_rows(),
            Some(ModuleKind::Media) => {
                let Some(shown) = self.bars.iter().find(|instance| instance.handle == bar).and_then(|instance| instance.bar.media_shown()) else {
                    return Vec::new();
                };
                let name = if shown.app_name.is_empty() {
                    catalog.text(UNNAMED_PLAYER).to_owned()
                } else {
                    shown.app_name.as_str().to_owned()
                };
                let mut rows = Vec::new();
                if self.player_window(shown.token).is_some() {
                    rows.push(row(MenuAction::GoToPlayer, catalog.fill(GO_TO_PLAYER, [&name]), false));
                }
                rows.push(FlyoutRow::Action {
                    action: MenuAction::HidePlayer,
                    label: catalog.fill(HIDE_PLAYER, [&name]),
                    note: refused,
                    separated: false,
                    confirm: None,
                    access: None,
                });
                rows
            }
            _ => Vec::new(),
        }
    }

    /// Run a status element's menu row, from `bar`'s menu.
    pub(in crate::app::state) fn run_status_menu_choice(&mut self, choice: MenuAction, bar: WindowHandle) {
        let chip = self.bar_for(bar).and_then(|instance| instance.bar.media_shown()).map(|shown| shown.token);
        match choice {
            MenuAction::LanguageSettings => {
                let page = privacy_page(IndicatorKind::Language);
                self.request_launch(page, LaunchRequest::open(page));
            }
            MenuAction::SoundSettings => self.request_launch("Sound settings", LaunchRequest::open(SOUND_SETTINGS_PAGE)),
            MenuAction::VolumeMixer => self.request_launch("Volume mixer", LaunchRequest::open(APPS_VOLUME_PAGE)),
            MenuAction::NetworkSettings => self.request_launch("Network settings", LaunchRequest::open(NETWORK_PAGE)),
            MenuAction::PowerSettings => {
                let page = windows_page(WindowsPage::PowerMode);
                self.request_launch(page, LaunchRequest::open(page));
            }
            MenuAction::GoToPlayer => {
                if let Some(token) = chip {
                    self.go_to_player(token);
                }
            }
            MenuAction::HidePlayer => {
                if let Some(token) = chip {
                    self.hide_player(token);
                }
            }
            _ => {}
        }
    }

    /// The handle bits of a window of the session `token`'s player on the
    /// bar, if one is.
    fn player_window(&self, token: u64) -> Option<isize> {
        let session = self.status.shown.media.session(token)?;
        let app_id = session.app_id.as_str();
        self.windows
            .model
            .entries()
            .iter()
            .find(|entry| {
                let window_app = entry.identity.as_ref().and_then(|identity| identity.app_user_model_id.as_deref());
                self.switchable(entry) && player_matches(app_id, window_app, program_path(entry))
            })
            .map(|entry| entry.bits())
    }

    /// Why no player can be hidden now, if none can: config.ini sets the
    /// list, or it holds the most already.
    fn hiding_refused(&self) -> Option<TextKey> {
        if self.settings.effective.is_locked(SettingKey::MediaHidden) {
            return Some(SET_IN_CONFIG);
        }
        (self.settings.effective.media.hidden_apps.len() >= MOST_HIDDEN_PLAYERS).then_some(HIDDEN_FULL)
    }

    /// Keep the session `token`'s player off the bar, as a step of the
    /// settings' history; never past the most, never over config.ini.
    fn hide_player(&mut self, token: u64) {
        let Some(session) = self.status.shown.media.session(token) else {
            return;
        };
        let app_id = session.app_id.as_str().to_owned();
        if app_id.is_empty() || self.settings.effective.media.hides(&app_id) || self.hiding_refused().is_some() {
            return;
        }
        let (name, _) = self.name_player(&app_id);
        let mut hidden = self.settings.effective.media.hidden_apps.clone();
        hidden.push(app_id);
        let label = Phrase::new(STEP_PLAYER_HIDDEN).with("app", name.as_str().to_owned());
        let operations = vec![Edit::MediaHidden(hidden).operation()];
        self.commit_settings_change(label, operations, None, None);
    }
}
