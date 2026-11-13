//! The Calendar and Quick settings pages and the Bar page's "On the bar":
//! the calendar files, each with its state and age and a way to choose
//! another or remove it; the next event on the bar; the world clocks and the
//! field that adds one, by a city's name or a time zone; the status
//! cluster's icons, naming the network and the guard on Bluetooth off; the
//! cities the field can add, browsed and narrowed by what it holds; the
//! volume's gestures, the media controls and the players kept off the bar;
//! and the order of the bar's end on the main screen, whose lists every change
//! copies before it edits them. Their lines are drawn and answered here,
//! apart from the shared row machinery.

// Submodules.
mod bar_order_draw;
mod cities;
mod draw;
mod input;
mod places;
mod players_draw;
mod tray_draw;
#[cfg(test)]
mod tray_input_tests;

pub(in crate::ui) use input::main_shows;

// -- Crate Imports --
use super::copy;
use super::pages::Page;
use super::rows::{Control, ON_OFF, RowId, RowSpec, row};
use crate::calendar::CivilDate;
use crate::config::{BarModule, SettingKey, StatusIcon};
use crate::locale::Catalog;
use crate::ui::AgendaFileState;

/// A list row's line.
pub(super) const LINE: f32 = 44.0;

pub(in crate::ui) const CALENDAR: &[RowSpec] = &[
    row(RowId::CalendarFiles, copy::CALENDAR_FILES, None, Control::Status),
    row(RowId::Agenda, copy::AGENDA, Some(SettingKey::CalendarAgenda), ON_OFF),
    row(
        RowId::NextEvent,
        copy::NEXT_EVENT,
        Some(SettingKey::CalendarNextEvent),
        ON_OFF,
    ),
    row(RowId::WorldClocks, copy::WORLD_CLOCKS, None, Control::Status),
    row(RowId::WorldPlace, copy::WORLD_PLACE, None, Control::Status),
    row(RowId::WorldCities, copy::WORLD_CITIES, None, Control::Status),
    row(
        RowId::ResetPage(Page::Calendar),
        copy::RESET_CALENDAR,
        None,
        Control::Confirm(copy::RESET_BUTTON),
    ),
];

pub(in crate::ui) const QUICK_SETTINGS: &[RowSpec] = &[
    row(RowId::StatusIcon(StatusIcon::Network), copy::ICON_NETWORK, Some(SettingKey::QuickIcons), Control::Checkbox),
    row(RowId::StatusIcon(StatusIcon::Volume), copy::ICON_VOLUME, Some(SettingKey::QuickIcons), Control::Checkbox),
    row(RowId::StatusIcon(StatusIcon::Battery), copy::ICON_BATTERY, Some(SettingKey::QuickIcons), Control::Checkbox),
    row(RowId::NetworkName, copy::NETWORK_NAME, Some(SettingKey::QuickNetworkName), ON_OFF),
    row(RowId::BluetoothGuard, copy::BLUETOOTH_GUARD, Some(SettingKey::QuickBluetoothGuard), ON_OFF),
    row(RowId::IndicatorApps, copy::INDICATOR_APPS, Some(SettingKey::QuickIndicatorApps), ON_OFF),
    row(RowId::QuietPresenting, copy::QUIET_PRESENTING, Some(SettingKey::QuietPresenting), ON_OFF),
    row(RowId::QuietHotkey, copy::QUIET_HOTKEY, Some(SettingKey::QuietHotkey), Control::Hotkey),
    row(RowId::QuietWindows, copy::QUIET_WINDOWS, None, Control::Button(copy::OPEN_WINDOWS_SETTINGS)),
    row(RowId::VolumeWheel, copy::VOLUME_WHEEL, Some(SettingKey::QuickWheel), ON_OFF),
    row(RowId::MiddleClick, copy::MIDDLE_CLICK, Some(SettingKey::QuickMiddleClick), ON_OFF),
    row(RowId::VolumePerApp, copy::VOLUME_PER_APP, Some(SettingKey::QuickMixer), ON_OFF),
    row(RowId::MediaControls, copy::MEDIA_CONTROLS, None, ON_OFF),
    row(RowId::MediaTitles, copy::MEDIA_TITLES, Some(SettingKey::MediaTitles), ON_OFF),
    row(
        RowId::MediaLinger,
        copy::MEDIA_LINGER,
        Some(SettingKey::MediaLinger),
        Control::Segmented(copy::LINGER_CHOICES),
    ),
    row(RowId::HiddenPlayers, copy::HIDDEN_PLAYERS, Some(SettingKey::MediaHidden), Control::Status),
    row(
        RowId::ResetPage(Page::QuickSettings),
        copy::RESET_QUICK_SETTINGS,
        None,
        Control::Confirm(copy::RESET_BUTTON),
    ),
];

pub(in crate::ui) const TRAY: &[RowSpec] = &[
    row(RowId::TrayIcons, copy::TRAY_ICONS, None, Control::Status),
];

/// "On the bar", on the Bar page, and the ways to the Calendar, Quick
/// settings and Tray pages.
pub(in crate::ui) const ON_THE_BAR: RowSpec =
    row(RowId::OnTheBar, copy::ON_THE_BAR, None, Control::Status);
pub(in crate::ui) const CALENDAR_PAGE: RowSpec =
    row(RowId::CalendarPage, copy::CALENDAR_PAGE, None, Control::Door(Page::Calendar));
pub(in crate::ui) const TRAY_PAGE: RowSpec = row(RowId::TrayPage, copy::TRAY_PAGE, None, Control::Door(Page::Tray));
pub(in crate::ui) const QUICK_SETTINGS_PAGE: RowSpec =
    row(RowId::QuickSettingsPage, copy::QUICK_SETTINGS_PAGE, None, Control::Door(Page::QuickSettings));

/// The modules "On the bar" lists: the media controls, which keep their own
/// place in the centre, and the end of the bar, which it orders.
pub(super) const ORDERED: [BarModule; 8] = [
    BarModule::Media,
    BarModule::Telemetry,
    BarModule::Tray,
    BarModule::QuickSettings,
    BarModule::Clock,
    BarModule::Date,
    BarModule::History,
    BarModule::Bell,
];

/// What "Reset" takes out on the Calendar page besides its switches: the
/// world clocks. The calendar files are the person's own and stay.
pub(in crate::ui) const RESET_KEYS: [SettingKey; 4] = [
    SettingKey::WorldZone(0),
    SettingKey::WorldZone(1),
    SettingKey::WorldLabel(0),
    SettingKey::WorldLabel(1),
];

/// A calendar file slot as the Calendar page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarFileLine {
    /// Its slot, from 0.
    pub slot: usize,
    /// The file's name alone.
    pub name: String,
    pub state: AgendaFileState,
    /// The local day it was last written, when known.
    pub updated: Option<CivilDate>,
    /// The events its last read left out.
    pub left_out: u32,
    /// It names the same file as the slot at this place, a file in Hexway's
    /// own folders, or no full path once expanded: it is not read.
    pub same_as: Option<usize>,
    pub own_folder: bool,
    pub not_local: bool,
}

/// What the Calendar page shows beside the settings themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CalendarModel {
    /// The set slots, in order.
    pub files: Vec<CalendarFileLine>,
    /// Today, for each file's age.
    pub today: Option<CivilDate>,
    /// Whether Windows knows each world clock slot's zone.
    pub zones_known: Vec<bool>,
    /// The players kept off the bar, by name, in the settings' order.
    pub player_names: Vec<String>,
    /// The tray icons Hexway holds now, for the Tray page.
    pub tray: Vec<TrayLine>,
}

/// A tray icon as the Tray page lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayLine {
    /// The icon's id while it lives.
    pub id: u64,
    /// Its tooltip's first line, as its app wrote it, or the fixed name of
    /// one of Windows' own icons.
    pub name: String,
    pub on_bar: bool,
    /// Where one of Windows' own icons Hexway shows its own of stands.
    pub windows: Option<WindowsTrayLine>,
}

/// One of Windows' own icons Hexway shows its own of, on the Tray page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowsTrayLine {
    /// Off by default: on no bar and among no hidden icons.
    Off,
    /// Brought back by the person: where `on_bar` says.
    BroughtBack,
    /// Brought back while Windows shows none: only its default stays to
    /// choose. `in_use_only` for one Windows shows only while an app uses it.
    Absent { in_use_only: bool },
}

/// A module's name, as "On the bar" lists it.
pub(super) fn module_name(module: BarModule) -> crate::locale::TextKey {
    match module {
        BarModule::Telemetry => copy::MODULE_TELEMETRY.label,
        BarModule::Date => copy::MODULE_DATE.label,
        BarModule::Media => copy::MODULE_MEDIA.label,
        BarModule::QuickSettings => copy::MODULE_QUICK_SETTINGS.label,
        BarModule::Bell => copy::MODULE_BELL.label,
        BarModule::History => copy::MODULE_HISTORY.label,
        BarModule::Tray => copy::MODULE_TRAY.label,
        _ => copy::MODULE_CLOCK.label,
    }
    .unwrap_or(copy::PAGE_CALENDAR)
}

/// How many lines a status row holds, so its height is known before it is
/// drawn.
pub(in crate::ui) fn status_lines(model: &super::SettingsModel, id: RowId) -> Option<usize> {
    Some(match id {
        RowId::CalendarFiles => {
            let free = model.settings.calendar_files.iter().any(Option::is_none);
            (model.calendar.files.len() + usize::from(free)).max(1)
        }
        RowId::WorldClocks => model.settings.world_clocks.iter().flatten().count().max(1),
        RowId::WorldPlace => 1,
        RowId::WorldCities => crate::ui::copy::PLACES.len(),
        RowId::OnTheBar => ORDERED.len(),
        RowId::HiddenPlayers => model.settings.media.hidden_apps.len().max(1),
        // Beside the Windows taskbar the row's reason stands for the list.
        RowId::TrayIcons if model.calendar.tray.is_empty() && !super::taskbar_page::replaces(model) => return None,
        RowId::TrayIcons => model.calendar.tray.len().max(1),
        _ => return None,
    })
}

/// The size of a status row's control in `room`: always under the row's
/// words, the width of the room.
pub(in crate::ui) fn status_control_size(
    model: &super::SettingsModel,
    spec: RowSpec,
    room: f32,
    _measure: &dyn Fn(&str, crate::render::TextStyle) -> f32,
    _catalog: &Catalog,
) -> Option<super::control_size::ControlSize> {
    if spec.control != Control::Status {
        return None;
    }
    let lines = status_lines(model, spec.id)?;
    let height = match spec.id {
        RowId::WorldPlace => crate::ui::controls::FIELD_HEIGHT,
        RowId::WorldCities => cities::cities_height(),
        _ => lines as f32 * LINE,
    };
    Some(super::control_size::ControlSize {
        width: room,
        height,
        forced_wide: true,
    })
}
