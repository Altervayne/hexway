//! Which settings differ from their defaults: a look key from its preset's
//! row (the preset itself from Corridor), every other key from the value it
//! takes when no file sets it. The settings app offers a reset only there.

// -- Crate Imports --
use super::EffectiveSettings;
use crate::config::account::{AccountLayout, NotchSize, Shown};
use crate::config::config_file::MonitoringConfig;
use crate::config::hives::EffectiveHives;
use crate::config::ring::EffectiveRing;
use crate::config::look::{
    BarWidth, ColourMode, EffectiveDock, EffectiveGlass, LanguageSetting, LookPreset, MotionSetting, PanelSide, SettingKey, SideItem, StartButtonMode,
    StartButtonSearch,
};
use crate::config::screens::{HotkeyScreen, NewScreens};
use crate::config::start::HotkeySetting;
use crate::config::status::{EffectiveMedia, EffectivePersonality, EffectiveQuickSettings, EffectiveQuiet};
use crate::config::windows::EffectiveWindowList;

impl EffectiveSettings {
    /// The keys whose value differs from its default, in key order.
    pub fn away_from_default(&self) -> Vec<SettingKey> {
        SettingKey::ALL
            .into_iter()
            .filter(|key| !self.is_default(*key))
            .collect()
    }

    fn is_default(&self, key: SettingKey) -> bool {
        let look = &self.look;
        let row = look.preset_row();
        let window_list = EffectiveWindowList::DEFAULT;
        let hives = EffectiveHives::DEFAULT;
        match key {
            SettingKey::Preset => look.preset == LookPreset::DEFAULT,
            SettingKey::Form => look.form == row.form,
            // Glass draws neither, whatever they are set to.
            SettingKey::BarStyle => look.glass.is_on() || look.bar_style == row.bar_style,
            SettingKey::StartStyle => look.glass.is_on() || look.start_style == row.start_style,
            SettingKey::Style => look.glass.style == EffectiveGlass::DEFAULT.style,
            SettingKey::Material => look.glass.material == EffectiveGlass::DEFAULT.material,
            SettingKey::LensColour => look.glass.lens_colour == EffectiveGlass::DEFAULT.lens_colour,
            SettingKey::Details => look.details == row.details,
            SettingKey::Thickness => {
                (look.thickness_logical_pixels - row.thickness_logical_pixels).abs() < 0.5
            }
            SettingKey::Width => look.width == BarWidth::DEFAULT,
            SettingKey::Accent => look.accent == row.accent,
            SettingKey::ClockSeconds => !look.clock_seconds,
            SettingKey::ShowDesktopButton => look.show_desktop_button,
            SettingKey::Motion => self.motion == MotionSetting::DEFAULT,
            SettingKey::StartHotkey => self.start_hotkey == HotkeySetting::DEFAULT,
            SettingKey::StartLockLayout => !self.start_lock_layout,
            SettingKey::DockStart => self.dock.start == EffectiveDock::DEFAULT.start,
            SettingKey::Magnification => self.dock.magnification == EffectiveDock::DEFAULT.magnification,
            SettingKey::DockRoom => self.dock.room == EffectiveDock::DEFAULT.room,
            SettingKey::Shelf => self.dock.shelf == EffectiveDock::DEFAULT.shelf,
            SettingKey::AppMenus => self.dock.app_menus == EffectiveDock::DEFAULT.app_menus,
            SettingKey::StepHotkey => self.dock.step_hotkey == EffectiveDock::DEFAULT.step_hotkey,
            SettingKey::RingHotkey => self.ring.hotkey == EffectiveRing::default().hotkey,
            SettingKey::RingSideButton => self.ring.side_button == EffectiveRing::default().side_button,
            SettingKey::RingMouseClick => self.ring.mouse_click == EffectiveRing::default().mouse_click,
            SettingKey::RingShape => self.ring.shape == EffectiveRing::default().shape,
            SettingKey::RingSize => self.ring.size == EffectiveRing::default().size,
            SettingKey::RingEditor => self.ring.editor == EffectiveRing::default().editor,
            SettingKey::StartSide => self.start_side == PanelSide::default(),
            SettingKey::StartSideItems => self.start_side_items == SideItem::default_items(),
            SettingKey::StartTerminal => self.start_terminal == crate::config::start::TerminalChoice::Automatic,
            SettingKey::WindowAlignment => self.window_list.alignment == window_list.alignment,
            SettingKey::WindowButtons => self.window_list.buttons == window_list.buttons,
            SettingKey::WindowGrouping => self.window_list.grouping == window_list.grouping,
            SettingKey::WindowShowPins => self.window_list.show_pins == window_list.show_pins,
            SettingKey::WindowScope => self.window_list.scope == window_list.scope,
            SettingKey::WindowExpand => {
                self.window_list.expand_windows == window_list.expand_windows
            }
            SettingKey::WindowPreviews => self.window_list.previews == window_list.previews,
            SettingKey::PreviewDelay => self.window_list.preview_delay == window_list.preview_delay,
            SettingKey::MinimizedPreviews => {
                self.window_list.minimized_previews == window_list.minimized_previews
            }
            SettingKey::SampleInterval => {
                self.monitoring.sample_interval == MonitoringConfig::default().sample_interval
            }
            SettingKey::HiveDefaultMode => self.hives.default_mode == hives.default_mode,
            SettingKey::HiveMemberTabs => self.hives.member_tabs == hives.member_tabs,
            SettingKey::HiveOutlines => self.hives.outlines == hives.outlines,
            SettingKey::HivePutBackHotkey => self.hives.put_back_hotkey == hives.put_back_hotkey,
            SettingKey::Language => self.language == LanguageSetting::Auto,
            SettingKey::NewScreens => self.new_screens == NewScreens::default(),
            SettingKey::HotkeyScreen => self.hotkey_screen == HotkeyScreen::default(),
            SettingKey::StartButton => look.start_button.mode == StartButtonMode::Logo,
            SettingKey::StartButtonIcon => look.start_button.icon.is_none(),
            SettingKey::StartButtonFocus => look.start_button.focus == (50, 50),
            SettingKey::StartButtonZoom => look.start_button.zoom == 100,
            SettingKey::StartButtonUnderline => look.start_button.underline,
            SettingKey::StartButtonSearch => look.start_button.search == StartButtonSearch::default(),
            SettingKey::Surfaces => look.surfaces == row.surfaces,
            SettingKey::Text => look.text.is_none(),
            SettingKey::ObjectColors => look.object_colors.is_empty(),
            SettingKey::Mode => look.mode == ColourMode::DEFAULT,
            SettingKey::LightSurfaces => look.light_surfaces == row.light_surfaces,
            SettingKey::LightText => look.light_text.is_none(),
            SettingKey::CalendarFile(slot) => self
                .calendar_files
                .get(usize::from(slot))
                .is_none_or(Option::is_none),
            SettingKey::CalendarNextEvent => !self.calendar_next_event,
            SettingKey::CalendarAgenda => self.calendar_agenda,
            SettingKey::QuickWheel => self.quick_settings.wheel == EffectiveQuickSettings::DEFAULT.wheel,
            SettingKey::QuickMiddleClick => {
                self.quick_settings.middle_click == EffectiveQuickSettings::DEFAULT.middle_click
            }
            SettingKey::QuickMixer => self.quick_settings.mixer == EffectiveQuickSettings::DEFAULT.mixer,
            SettingKey::MediaTitles => self.media.titles == EffectiveMedia::default().titles,
            SettingKey::MediaLinger => self.media.linger == EffectiveMedia::default().linger,
            SettingKey::MediaHidden => self.media.hidden_apps.is_empty(),
            SettingKey::MediaPlace => self.media.place == EffectiveMedia::default().place,
            SettingKey::MediaPlaceCentred => self.media.place_centred == EffectiveMedia::default().place_centred,
            SettingKey::QuickIcons => self.quick_settings.icons == EffectiveQuickSettings::DEFAULT.icons,
            SettingKey::QuickNetworkName => {
                self.quick_settings.network_name == EffectiveQuickSettings::DEFAULT.network_name
            }
            SettingKey::QuickBluetoothGuard => {
                self.quick_settings.bluetooth_guard == EffectiveQuickSettings::DEFAULT.bluetooth_guard
            }
            SettingKey::LookForUpdates => !self.updates.check,
            SettingKey::LivingMark => self.personality.living_mark == EffectivePersonality::DEFAULT.living_mark,
            SettingKey::CalmOnSaver => self.personality.calm_on_saver == EffectivePersonality::DEFAULT.calm_on_saver,
            SettingKey::StartupReveal => {
                self.personality.startup_reveal == EffectivePersonality::DEFAULT.startup_reveal
            }
            SettingKey::QuickIndicatorApps => {
                self.quick_settings.indicator_apps == EffectiveQuickSettings::DEFAULT.indicator_apps
            }
            SettingKey::QuietPresenting => self.quiet.presenting == EffectiveQuiet::DEFAULT.presenting,
            SettingKey::QuietHotkey => self.quiet.hotkey == EffectiveQuiet::DEFAULT.hotkey,
            SettingKey::TrayHotkey => self.tray.hotkey == crate::config::tray::EffectiveTray::DEFAULT.hotkey,
            SettingKey::HistoryHotkey => {
                self.history.hotkey == crate::config::history_hotkey::EffectiveHistory::DEFAULT.hotkey
            }
            SettingKey::LeaveWinKeyTo => {
                self.keys.win_key_exclusions == crate::config::keys::built_in_win_key_exclusions()
            }
            SettingKey::AccountAlias => !matches!(self.account.name, Shown::Own(_)),
            SettingKey::AccountPicture => !matches!(self.account.picture, Shown::Own(_)),
            SettingKey::AccountPictureFocus => {
                !matches!(&self.account.picture, Shown::Own(picture) if picture.focus != (50, 50))
            }
            SettingKey::AccountPictureZoom => {
                !matches!(&self.account.picture, Shown::Own(picture) if picture.zoom != 100)
            }
            SettingKey::AccountLayout => self.account.layout == AccountLayout::Compact,
            SettingKey::AccountNotchSize => self.account.notch_size == NotchSize::Medium,
            SettingKey::WorldZone(slot) => self
                .world_clocks
                .get(usize::from(slot))
                .is_none_or(Option::is_none),
            SettingKey::WorldLabel(slot) => self
                .world_clocks
                .get(usize::from(slot))
                .is_none_or(|clock| clock.as_ref().is_none_or(|clock| clock.label.is_none())),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::look::{BarForm, LookLayer, LookPreset, SettingKey};
    use crate::config::{ConfigFile, ScreenFacts, resolve};

    fn away(settings: &LookLayer) -> Vec<SettingKey> {
        let screens = [ScreenFacts {
            device_name: r"\\.\DISPLAY1",
            is_main: true,
            is_primary: true,
            bar: None,
        }];
        resolve(settings, &ConfigFile::default(), &screens, crate::config::ThemeRules::UNCHECKED)
            .settings
            .away_from_default()
    }

    #[test]
    fn a_look_key_is_measured_against_its_presets_row() {
        assert!(away(&LookLayer::default()).is_empty());
        let bridge = LookLayer {
            preset: Some(LookPreset::Bridge),
            ..LookLayer::default()
        };
        assert_eq!(away(&bridge), [SettingKey::Preset]);
        let islands_on_bridge = LookLayer {
            form: Some(BarForm::Islands),
            ..bridge
        };
        assert_eq!(away(&islands_on_bridge), [SettingKey::Preset]);
        let docked = LookLayer {
            form: Some(BarForm::Islands),
            ..LookLayer::default()
        };
        assert_eq!(away(&docked), [SettingKey::Form]);
    }
}
