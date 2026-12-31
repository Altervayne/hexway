//! Where each singleton key lives: its section and its name as Hexway writes
//! it. Both files read every key through this one table, so a key is spelled
//! once.

// -- Crate Imports --
use super::setting_key::SettingKey;
use super::dock_keys::{KEY_APP_MENUS, KEY_DOCK_ROOM, KEY_DOCK_START, KEY_MAGNIFICATION, KEY_SHELF, KEY_STEP_HOTKEY, SECTION_DOCK};
use super::glass_keys::{KEY_LENS_COLOUR, KEY_MATERIAL, KEY_STYLE};
use super::look_keys::{
    KEY_ACCENT, KEY_BAR_STYLE, KEY_DETAILS, KEY_FORM, KEY_HOTKEY, KEY_LOCK_LAYOUT, KEY_MOTION,
    KEY_PRESET, KEY_SHOW_DESKTOP_BUTTON, KEY_SIDE, KEY_SIDE_ITEMS, KEY_START_STYLE, KEY_TERMINAL, KEY_THICKNESS, KEY_WIDTH,
    SECTION_COLORS, SECTION_LOOK, SECTION_START,
};
use super::colors::{KEY_OBJECT_COLORS, KEY_SURFACES, KEY_TEXT};
use super::light_colors::{KEY_LIGHT_SURFACES, KEY_LIGHT_TEXT, KEY_MODE};
use super::region_keys::{KEY_LANGUAGE, SECTION_REGION};
use super::start_button::{
    KEY_START_BUTTON, KEY_START_BUTTON_FOCUS, KEY_START_BUTTON_ICON, KEY_START_BUTTON_SEARCH,
    KEY_START_BUTTON_UNDERLINE, KEY_START_BUTTON_ZOOM,
};
use super::status_keys::{KEY_SAMPLE_INTERVAL, KEY_SECONDS, SECTION_CLOCK, SECTION_MONITORING};
use crate::config::ring::{
    KEY_MOUSE_CLICK, KEY_RING_EDITOR, KEY_RING_HOTKEY, KEY_RING_SHAPE, KEY_RING_SIZE, KEY_SIDE_BUTTON, SECTION_QUICK_RING,
};
use crate::config::screens::{KEY_HOTKEY_SCREEN, KEY_NEW_SCREENS, SECTION_SCREENS};
use crate::config::status::{
    CentredMediaPlace, KEY_AGENDA, KEY_BLUETOOTH_GUARD, KEY_CALM_ON_SAVER, KEY_HIDDEN_APPS, KEY_ICONS, KEY_INDICATOR_APPS, KEY_LINGER,
    KEY_LIVING_MARK, KEY_MIDDLE_CLICK, KEY_MIXER, KEY_NETWORK_NAME, KEY_NEXT_EVENT, KEY_PLACE, KEY_PLACE_CENTERED,
    KEY_PRESENTING, KEY_QUIET_HOTKEY, KEY_STARTUP_REVEAL, KEY_TITLES, KEY_WHEEL, OLDER_KEY_PLACE_CENTRED,
    SECTION_CALENDAR, SECTION_MEDIA,
    SECTION_PERSONALITY,
    SECTION_QUICK_SETTINGS, SECTION_QUIET, calendar_file_key, world_label_key, world_zone_key,
};
use crate::config::account::{
    KEY_ALIAS, KEY_LAYOUT, KEY_NOTCH_SIZE, KEY_PICTURE, KEY_PICTURE_FOCUS, KEY_PICTURE_ZOOM, SECTION_ACCOUNT,
};
use crate::config::hives::{
    KEY_DEFAULT_MODE, KEY_MEMBER_TABS, KEY_OUTLINES, KEY_PUT_BACK_HOTKEY, SECTION_HIVES,
};
use crate::config::update::{KEY_CHECK, SECTION_UPDATES};
use crate::config::windows::{
    KEY_ALIGNMENT, KEY_BUTTONS, KEY_EXPAND_WINDOWS, KEY_GROUPING, KEY_MINIMIZED_PREVIEWS, KEY_PREVIEW_DELAY,
    KEY_PREVIEWS, KEY_SCOPE, KEY_SHOW_PINS, SECTION_WINDOW_LIST,
};

impl SettingKey {
    /// The section the key lives in.
    pub(in crate::config) fn section(self) -> &'static str {
        match self {
            SettingKey::Accent
            | SettingKey::Surfaces
            | SettingKey::Text
            | SettingKey::ObjectColors
            | SettingKey::Mode
            | SettingKey::LightSurfaces
            | SettingKey::LightText => SECTION_COLORS,
            SettingKey::StartHotkey
            | SettingKey::StartLockLayout
            | SettingKey::StartSide
            | SettingKey::StartSideItems
            | SettingKey::StartTerminal
            | SettingKey::HotkeyScreen => SECTION_START,
            SettingKey::WindowAlignment
            | SettingKey::WindowButtons
            | SettingKey::WindowGrouping
            | SettingKey::WindowShowPins
            | SettingKey::WindowScope
            | SettingKey::WindowExpand
            | SettingKey::WindowPreviews
            | SettingKey::PreviewDelay
            | SettingKey::MinimizedPreviews => SECTION_WINDOW_LIST,
            SettingKey::ClockSeconds | SettingKey::WorldZone(_) | SettingKey::WorldLabel(_) => {
                SECTION_CLOCK
            }
            SettingKey::SampleInterval => SECTION_MONITORING,
            SettingKey::DockStart
            | SettingKey::Magnification
            | SettingKey::DockRoom
            | SettingKey::Shelf
            | SettingKey::AppMenus
            | SettingKey::StepHotkey => SECTION_DOCK,
            SettingKey::Language => SECTION_REGION,
            SettingKey::RingHotkey
            | SettingKey::RingSideButton
            | SettingKey::RingMouseClick
            | SettingKey::RingShape
            | SettingKey::RingSize
            | SettingKey::RingEditor => SECTION_QUICK_RING,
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
            SettingKey::HistoryHotkey => crate::config::history_hotkey::SECTION_HISTORY_HOTKEY,
            SettingKey::LeaveWinKeyTo => crate::config::keys::SECTION_KEYS,
            SettingKey::MediaTitles
            | SettingKey::MediaLinger
            | SettingKey::MediaHidden
            | SettingKey::MediaPlace
            | SettingKey::MediaPlaceCentred => SECTION_MEDIA,
            SettingKey::LivingMark | SettingKey::CalmOnSaver | SettingKey::StartupReveal => SECTION_PERSONALITY,
            SettingKey::AccountAlias
            | SettingKey::AccountPicture
            | SettingKey::AccountPictureFocus
            | SettingKey::AccountPictureZoom
            | SettingKey::AccountLayout
            | SettingKey::AccountNotchSize => SECTION_ACCOUNT,
            SettingKey::LookForUpdates => SECTION_UPDATES,
            _ => SECTION_LOOK,
        }
    }

    /// The key as Hexway writes it.
    pub(in crate::config) fn name(self) -> &'static str {
        match self {
            SettingKey::Preset => KEY_PRESET,
            SettingKey::Form => KEY_FORM,
            SettingKey::BarStyle => KEY_BAR_STYLE,
            SettingKey::Style => KEY_STYLE,
            SettingKey::Material => KEY_MATERIAL,
            SettingKey::LensColour => KEY_LENS_COLOUR,
            SettingKey::Details => KEY_DETAILS,
            SettingKey::Thickness => KEY_THICKNESS,
            SettingKey::Width => KEY_WIDTH,
            SettingKey::Accent => KEY_ACCENT,
            SettingKey::StartStyle => KEY_START_STYLE,
            SettingKey::StartHotkey => KEY_HOTKEY,
            SettingKey::StartLockLayout => KEY_LOCK_LAYOUT,
            SettingKey::StartSide => KEY_SIDE,
            SettingKey::StartSideItems => KEY_SIDE_ITEMS,
            SettingKey::StartTerminal => KEY_TERMINAL,
            SettingKey::DockStart => KEY_DOCK_START,
            SettingKey::Magnification => KEY_MAGNIFICATION,
            SettingKey::DockRoom => KEY_DOCK_ROOM,
            SettingKey::Shelf => KEY_SHELF,
            SettingKey::AppMenus => KEY_APP_MENUS,
            SettingKey::StepHotkey => KEY_STEP_HOTKEY,
            SettingKey::RingHotkey => KEY_RING_HOTKEY,
            SettingKey::RingSideButton => KEY_SIDE_BUTTON,
            SettingKey::RingMouseClick => KEY_MOUSE_CLICK,
            SettingKey::RingShape => KEY_RING_SHAPE,
            SettingKey::RingSize => KEY_RING_SIZE,
            SettingKey::RingEditor => KEY_RING_EDITOR,
            SettingKey::WindowAlignment => KEY_ALIGNMENT,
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
            SettingKey::MinimizedPreviews => KEY_MINIMIZED_PREVIEWS,
            SettingKey::ClockSeconds => KEY_SECONDS,
            SettingKey::ShowDesktopButton => KEY_SHOW_DESKTOP_BUTTON,
            SettingKey::SampleInterval => KEY_SAMPLE_INTERVAL,
            SettingKey::Language => KEY_LANGUAGE,
            SettingKey::NewScreens => KEY_NEW_SCREENS,
            SettingKey::HotkeyScreen => KEY_HOTKEY_SCREEN,
            SettingKey::StartButton => KEY_START_BUTTON,
            SettingKey::StartButtonIcon => KEY_START_BUTTON_ICON,
            SettingKey::StartButtonFocus => KEY_START_BUTTON_FOCUS,
            SettingKey::StartButtonZoom => KEY_START_BUTTON_ZOOM,
            SettingKey::StartButtonUnderline => KEY_START_BUTTON_UNDERLINE,
            SettingKey::StartButtonSearch => KEY_START_BUTTON_SEARCH,
            SettingKey::Surfaces => KEY_SURFACES,
            SettingKey::Text => KEY_TEXT,
            SettingKey::ObjectColors => KEY_OBJECT_COLORS,
            SettingKey::Mode => KEY_MODE,
            SettingKey::LightSurfaces => KEY_LIGHT_SURFACES,
            SettingKey::LightText => KEY_LIGHT_TEXT,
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
            SettingKey::MediaPlace => KEY_PLACE,
            SettingKey::MediaPlaceCentred => KEY_PLACE_CENTERED,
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
            SettingKey::HistoryHotkey => crate::config::history_hotkey::KEY_HISTORY_HOTKEY,
            SettingKey::LookForUpdates => KEY_CHECK,
            SettingKey::LeaveWinKeyTo => crate::config::keys::KEY_LEAVE_WIN_KEY_TO,
            SettingKey::AccountAlias => KEY_ALIAS,
            SettingKey::AccountPicture => KEY_PICTURE,
            SettingKey::AccountPictureFocus => KEY_PICTURE_FOCUS,
            SettingKey::AccountPictureZoom => KEY_PICTURE_ZOOM,
            SettingKey::AccountLayout => KEY_LAYOUT,
            SettingKey::AccountNotchSize => KEY_NOTCH_SIZE,
        }
    }

    /// The name an earlier build wrote the key under. It is still read, and
    /// wins when both are written: Hexway never leaves it behind, so only an
    /// earlier build can have written it beside the new one, and later. Every
    /// write and reset takes it out.
    pub(in crate::config) fn older_name(self) -> Option<&'static str> {
        match self {
            SettingKey::MediaPlaceCentred => Some(OLDER_KEY_PLACE_CENTRED),
            _ => None,
        }
    }

    /// The names the key is read under, the one that wins first.
    pub(in crate::config) fn read_names(self) -> impl Iterator<Item = &'static str> {
        self.older_name().into_iter().chain([self.name()])
    }

    /// Whether `value` written under the key's older name reads as one of
    /// the key's values: an older name that does not read gives way.
    fn older_reads(self, value: &str) -> bool {
        match self {
            SettingKey::MediaPlaceCentred => CentredMediaPlace::parse(value).is_ok(),
            _ => false,
        }
    }

    /// The value the key takes from its names, `value_of` giving a name's
    /// value and `text` that value's text: the older name's while it reads,
    /// else the name Hexway writes.
    pub(in crate::config) fn winning_value<Value>(
        self,
        value_of: impl Fn(&'static str) -> Option<Value>,
        text: impl Fn(&Value) -> &str,
    ) -> Option<Value> {
        let older = self.older_name().and_then(&value_of).filter(|value| self.older_reads(text(value).trim()));
        older.or_else(|| value_of(self.name()))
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
