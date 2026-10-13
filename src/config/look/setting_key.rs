//! One key of a singleton section, named for locks and edits: the look and
//! colours, `[start]`, `[window_list]`, `[hives]`, `[clock]`, `[monitoring]`,
//! `[region]`, `[calendar]`, `[quick_settings]`, `[media]`, `[personality]` and `[quiet]`. Both files read
//! every one of them through the same key table, so a key is spelled once.

// -- Crate Imports --
use super::look_keys::{
    KEY_ACCENT, KEY_BAND, KEY_BAR_STYLE, KEY_DETAILS, KEY_FORM, KEY_HOTKEY, KEY_LOCK_LAYOUT,
    KEY_MOTION, KEY_PRESET, KEY_START_STYLE, KEY_THICKNESS, KEY_WIDTH, SECTION_COLORS,
    SECTION_LOOK, SECTION_START,
};
use super::colors::{KEY_OBJECT_COLORS, KEY_SURFACES, KEY_TEXT};
use super::region_keys::{KEY_LANGUAGE, SECTION_REGION};
use super::start_button::{
    KEY_START_BUTTON, KEY_START_BUTTON_FOCUS, KEY_START_BUTTON_ICON, KEY_START_BUTTON_UNDERLINE,
    KEY_START_BUTTON_ZOOM,
};
use super::status_keys::{KEY_SAMPLE_INTERVAL, KEY_SECONDS, SECTION_CLOCK, SECTION_MONITORING};
use crate::config::screens::{KEY_HOTKEY_SCREEN, KEY_NEW_SCREENS, SECTION_SCREENS};
use crate::config::status::{
    KEY_AGENDA, KEY_BLUETOOTH_GUARD, KEY_CALM_ON_SAVER, KEY_HIDDEN_APPS, KEY_ICONS, KEY_INDICATOR_APPS, KEY_LINGER,
    KEY_LIVING_MARK, KEY_MIDDLE_CLICK, KEY_MIXER, KEY_NETWORK_NAME, KEY_NEXT_EVENT, KEY_PRESENTING, KEY_QUIET_HOTKEY,
    KEY_STARTUP_REVEAL, KEY_TITLES, KEY_WHEEL, SECTION_CALENDAR, SECTION_MEDIA, SECTION_PERSONALITY,
    SECTION_QUICK_SETTINGS, SECTION_QUIET, calendar_file_key, world_label_key, world_zone_key,
};
use crate::config::hives::{
    KEY_DEFAULT_MODE, KEY_MEMBER_TABS, KEY_OUTLINES, KEY_PUT_BACK_HOTKEY, SECTION_HIVES,
};
use crate::config::windows::{
    KEY_BUTTONS, KEY_EXPAND_WINDOWS, KEY_GROUPING, KEY_PREVIEW_DELAY, KEY_PREVIEWS, KEY_SCOPE,
    KEY_SHOW_PINS, SECTION_WINDOW_LIST,
};

/// One singleton key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingKey {
    Preset,
    Form,
    BarStyle,
    Details,
    Thickness,
    Width,
    Accent,
    StartStyle,
    StartHotkey,
    StartLockLayout,
    StartBand,
    WindowButtons,
    WindowGrouping,
    WindowShowPins,
    WindowScope,
    WindowExpand,
    HiveDefaultMode,
    HiveMemberTabs,
    HiveOutlines,
    HivePutBackHotkey,
    Motion,
    WindowPreviews,
    PreviewDelay,
    ClockSeconds,
    SampleInterval,
    Language,
    NewScreens,
    HotkeyScreen,
    StartButton,
    StartButtonIcon,
    StartButtonFocus,
    StartButtonZoom,
    StartButtonUnderline,
    Surfaces,
    Text,
    ObjectColors,
    /// One calendar file slot, from 0.
    CalendarFile(u8),
    /// Whether the bar names the next event, and whether the calendar shows
    /// the agenda.
    CalendarNextEvent,
    CalendarAgenda,
    /// A world clock's zone and its own name, by slot from 0.
    WorldZone(u8),
    WorldLabel(u8),
    /// The wheel changes the volume, a middle click mutes, and the panel
    /// offers each app's volume.
    QuickWheel,
    QuickMiddleClick,
    QuickMixer,
    /// The cluster's icons, the network's name, and the Bluetooth guard.
    QuickIcons,
    QuickNetworkName,
    QuickBluetoothGuard,
    /// The media controls' titles, how long a paused player stays, and the
    /// players kept off the bar.
    MediaTitles,
    MediaLinger,
    MediaHidden,
    /// The living mark, the calm on energy saver, and the startup reveal.
    LivingMark,
    CalmOnSaver,
    StartupReveal,
    /// The indicators name the apps using a device.
    QuickIndicatorApps,
    /// Quiet mode while presenting, and its shortcut.
    QuietPresenting,
    QuietHotkey,
    /// The shortcut to the tray's keyboard panel.
    TrayHotkey,
    /// The apps that keep the Windows key while they are in front.
    LeaveWinKeyTo,
}

impl SettingKey {
    /// Every key, for the locks `config.ini` sets.
    pub const ALL: [SettingKey; 63] = [
        SettingKey::Preset,
        SettingKey::Form,
        SettingKey::BarStyle,
        SettingKey::Details,
        SettingKey::Thickness,
        SettingKey::Width,
        SettingKey::Accent,
        SettingKey::StartStyle,
        SettingKey::StartHotkey,
        SettingKey::StartLockLayout,
        SettingKey::StartBand,
        SettingKey::WindowButtons,
        SettingKey::WindowGrouping,
        SettingKey::WindowShowPins,
        SettingKey::WindowScope,
        SettingKey::WindowExpand,
        SettingKey::HiveDefaultMode,
        SettingKey::HiveMemberTabs,
        SettingKey::HiveOutlines,
        SettingKey::HivePutBackHotkey,
        SettingKey::Motion,
        SettingKey::WindowPreviews,
        SettingKey::PreviewDelay,
        SettingKey::ClockSeconds,
        SettingKey::SampleInterval,
        SettingKey::Language,
        SettingKey::NewScreens,
        SettingKey::HotkeyScreen,
        SettingKey::StartButton,
        SettingKey::StartButtonIcon,
        SettingKey::StartButtonFocus,
        SettingKey::StartButtonZoom,
        SettingKey::StartButtonUnderline,
        SettingKey::Surfaces,
        SettingKey::Text,
        SettingKey::ObjectColors,
        SettingKey::CalendarFile(0),
        SettingKey::CalendarFile(1),
        SettingKey::CalendarFile(2),
        SettingKey::CalendarFile(3),
        SettingKey::CalendarNextEvent,
        SettingKey::CalendarAgenda,
        SettingKey::WorldZone(0),
        SettingKey::WorldZone(1),
        SettingKey::WorldLabel(0),
        SettingKey::WorldLabel(1),
        SettingKey::QuickWheel,
        SettingKey::QuickMiddleClick,
        SettingKey::QuickMixer,
        SettingKey::QuickIcons,
        SettingKey::QuickNetworkName,
        SettingKey::QuickBluetoothGuard,
        SettingKey::MediaTitles,
        SettingKey::MediaLinger,
        SettingKey::MediaHidden,
        SettingKey::LivingMark,
        SettingKey::CalmOnSaver,
        SettingKey::StartupReveal,
        SettingKey::QuickIndicatorApps,
        SettingKey::QuietPresenting,
        SettingKey::QuietHotkey,
        SettingKey::TrayHotkey,
        SettingKey::LeaveWinKeyTo,
    ];

    /// The section the key lives in.
    pub(in crate::config) fn section(self) -> &'static str {
        match self {
            SettingKey::Accent
            | SettingKey::Surfaces
            | SettingKey::Text
            | SettingKey::ObjectColors => SECTION_COLORS,
            SettingKey::StartHotkey
            | SettingKey::StartLockLayout
            | SettingKey::StartBand
            | SettingKey::HotkeyScreen => SECTION_START,
            SettingKey::WindowButtons
            | SettingKey::WindowGrouping
            | SettingKey::WindowShowPins
            | SettingKey::WindowScope
            | SettingKey::WindowExpand
            | SettingKey::WindowPreviews
            | SettingKey::PreviewDelay => SECTION_WINDOW_LIST,
            SettingKey::ClockSeconds | SettingKey::WorldZone(_) | SettingKey::WorldLabel(_) => {
                SECTION_CLOCK
            }
            SettingKey::SampleInterval => SECTION_MONITORING,
            SettingKey::Language => SECTION_REGION,
            SettingKey::NewScreens => SECTION_SCREENS,
            SettingKey::HiveDefaultMode
            | SettingKey::HiveMemberTabs
            | SettingKey::HiveOutlines
            | SettingKey::HivePutBackHotkey => SECTION_HIVES,
            SettingKey::CalendarFile(_) | SettingKey::CalendarNextEvent | SettingKey::CalendarAgenda => {
                SECTION_CALENDAR
            }
            SettingKey::QuickWheel
            | SettingKey::QuickMiddleClick
            | SettingKey::QuickMixer
            | SettingKey::QuickIcons
            | SettingKey::QuickNetworkName
            | SettingKey::QuickBluetoothGuard
            | SettingKey::QuickIndicatorApps => SECTION_QUICK_SETTINGS,
            SettingKey::QuietPresenting | SettingKey::QuietHotkey => SECTION_QUIET,
            SettingKey::TrayHotkey => crate::config::tray::SECTION_TRAY,
            SettingKey::LeaveWinKeyTo => crate::config::keys::SECTION_KEYS,
            SettingKey::MediaTitles | SettingKey::MediaLinger | SettingKey::MediaHidden => SECTION_MEDIA,
            SettingKey::LivingMark | SettingKey::CalmOnSaver | SettingKey::StartupReveal => SECTION_PERSONALITY,
            _ => SECTION_LOOK,
        }
    }

    /// The key as Hexway writes it.
    pub(in crate::config) fn name(self) -> &'static str {
        match self {
            SettingKey::Preset => KEY_PRESET,
            SettingKey::Form => KEY_FORM,
            SettingKey::BarStyle => KEY_BAR_STYLE,
            SettingKey::Details => KEY_DETAILS,
            SettingKey::Thickness => KEY_THICKNESS,
            SettingKey::Width => KEY_WIDTH,
            SettingKey::Accent => KEY_ACCENT,
            SettingKey::StartStyle => KEY_START_STYLE,
            SettingKey::StartHotkey => KEY_HOTKEY,
            SettingKey::StartLockLayout => KEY_LOCK_LAYOUT,
            SettingKey::StartBand => KEY_BAND,
            SettingKey::WindowButtons => KEY_BUTTONS,
            SettingKey::WindowGrouping => KEY_GROUPING,
            SettingKey::WindowShowPins => KEY_SHOW_PINS,
            SettingKey::WindowScope => KEY_SCOPE,
            SettingKey::WindowExpand => KEY_EXPAND_WINDOWS,
            SettingKey::HiveDefaultMode => KEY_DEFAULT_MODE,
            SettingKey::HiveMemberTabs => KEY_MEMBER_TABS,
            SettingKey::HiveOutlines => KEY_OUTLINES,
            SettingKey::HivePutBackHotkey => KEY_PUT_BACK_HOTKEY,
            SettingKey::Motion => KEY_MOTION,
            SettingKey::WindowPreviews => KEY_PREVIEWS,
            SettingKey::PreviewDelay => KEY_PREVIEW_DELAY,
            SettingKey::ClockSeconds => KEY_SECONDS,
            SettingKey::SampleInterval => KEY_SAMPLE_INTERVAL,
            SettingKey::Language => KEY_LANGUAGE,
            SettingKey::NewScreens => KEY_NEW_SCREENS,
            SettingKey::HotkeyScreen => KEY_HOTKEY_SCREEN,
            SettingKey::StartButton => KEY_START_BUTTON,
            SettingKey::StartButtonIcon => KEY_START_BUTTON_ICON,
            SettingKey::StartButtonFocus => KEY_START_BUTTON_FOCUS,
            SettingKey::StartButtonZoom => KEY_START_BUTTON_ZOOM,
            SettingKey::StartButtonUnderline => KEY_START_BUTTON_UNDERLINE,
            SettingKey::Surfaces => KEY_SURFACES,
            SettingKey::Text => KEY_TEXT,
            SettingKey::ObjectColors => KEY_OBJECT_COLORS,
            SettingKey::CalendarFile(slot) => calendar_file_key(usize::from(slot)),
            SettingKey::CalendarNextEvent => KEY_NEXT_EVENT,
            SettingKey::CalendarAgenda => KEY_AGENDA,
            SettingKey::WorldZone(slot) => world_zone_key(usize::from(slot)),
            SettingKey::WorldLabel(slot) => world_label_key(usize::from(slot)),
            SettingKey::QuickWheel => KEY_WHEEL,
            SettingKey::QuickMiddleClick => KEY_MIDDLE_CLICK,
            SettingKey::QuickMixer => KEY_MIXER,
            SettingKey::MediaTitles => KEY_TITLES,
            SettingKey::MediaLinger => KEY_LINGER,
            SettingKey::MediaHidden => KEY_HIDDEN_APPS,
            SettingKey::QuickIcons => KEY_ICONS,
            SettingKey::QuickNetworkName => KEY_NETWORK_NAME,
            SettingKey::QuickBluetoothGuard => KEY_BLUETOOTH_GUARD,
            SettingKey::LivingMark => KEY_LIVING_MARK,
            SettingKey::CalmOnSaver => KEY_CALM_ON_SAVER,
            SettingKey::StartupReveal => KEY_STARTUP_REVEAL,
            SettingKey::QuickIndicatorApps => KEY_INDICATOR_APPS,
            SettingKey::QuietPresenting => KEY_PRESENTING,
            SettingKey::QuietHotkey => KEY_QUIET_HOTKEY,
            SettingKey::TrayHotkey => crate::config::tray::KEY_TRAY_HOTKEY,
            SettingKey::LeaveWinKeyTo => crate::config::keys::KEY_LEAVE_WIN_KEY_TO,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SettingKey;

    #[test]
    fn every_key_is_listed_once_and_no_two_share_a_section_and_name() {
        for (index, key) in SettingKey::ALL.iter().enumerate() {
            for other in &SettingKey::ALL[index + 1..] {
                assert_ne!(key, other);
                assert!(
                    (key.section(), key.name()) != (other.section(), other.name()),
                    "{key:?} and {other:?}"
                );
            }
        }
    }
}
