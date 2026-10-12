//! The Calendar page and the Bar page's "On the bar": the calendar files,
//! each with its state and age and a way to choose another or remove it; the
//! next event on the bar; the world clocks and the field that adds one, by a
//! city's name or a time zone; and the order of the bar's end on the main
//! screen, whose lists every change copies before it edits them. Their lines
//! are drawn and answered here, apart from the shared row machinery.

// Submodules.
mod bar_order_draw;
mod draw;
mod input;
mod places;

// -- Crate Imports --
use super::copy;
use super::pages::Page;
use super::rows::{Control, ON_OFF, RowId, RowSpec, row};
use crate::calendar::CivilDate;
use crate::config::{BarModule, SettingKey};
use crate::locale::Catalog;
use crate::ui::AgendaFileState;

/// A list row's line.
pub(super) const LINE: f32 = 44.0;

pub(in crate::ui) const CALENDAR: &[RowSpec] = &[
    row(
        RowId::CalendarBack,
        copy::CALENDAR_BACK,
        None,
        Control::Button(copy::COLOURS_BACK_BUTTON),
    ),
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
    row(
        RowId::ResetPage(Page::Calendar),
        copy::RESET_CALENDAR,
        None,
        Control::Confirm(copy::RESET_BUTTON),
    ),
];

/// "On the bar", on the Bar page, and the way to the Calendar page.
pub(in crate::ui) const ON_THE_BAR: RowSpec =
    row(RowId::OnTheBar, copy::ON_THE_BAR, None, Control::Status);
pub(in crate::ui) const CALENDAR_PAGE: RowSpec = row(
    RowId::CalendarPage,
    copy::CALENDAR_PAGE,
    None,
    Control::Button(copy::CALENDAR_PAGE_BUTTON),
);

/// The modules "On the bar" orders: the end of the bar, those with
/// something to draw.
pub(super) const ORDERED: [BarModule; 3] = [BarModule::Telemetry, BarModule::Clock, BarModule::Date];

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
}

/// A module's name, as "On the bar" lists it.
pub(super) fn module_name(module: BarModule) -> crate::locale::TextKey {
    match module {
        BarModule::Telemetry => copy::MODULE_TELEMETRY.label,
        BarModule::Date => copy::MODULE_DATE.label,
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
        RowId::OnTheBar => ORDERED.len(),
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
    let height = if spec.id == RowId::WorldPlace {
        crate::ui::controls::FIELD_HEIGHT
    } else {
        lines as f32 * LINE
    };
    Some(super::control_size::ControlSize {
        width: room,
        height,
        forced_wide: true,
    })
}
