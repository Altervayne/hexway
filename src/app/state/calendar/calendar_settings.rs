//! The calendar on Hexway's settings: what the Calendar page shows of each
//! set file (its name, its state, the day it was last written) and whether
//! Windows knows each world clock's zone; a file picked for a slot, written
//! as one step; and the settings window opened on a page, as the calendar's
//! links ask.

// -- Crate Imports --
use super::calendar_feed::file_state;
use super::{Refusal, local_moment};
use crate::app::state::AppState;
use crate::app::state::settings_lifecycle::SettingsOpening;
use crate::calendar::ZoneProvider;
use crate::config::{CalendarPath, Edit, calendar_file_name};
use crate::platform::WindowsZones;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{CalendarFileLine, CalendarModel, Page};

impl AppState {
    /// What the Calendar page shows beside the settings.
    pub(in crate::app::state) fn calendar_settings_model(&self) -> CalendarModel {
        let paths = self.calendar_slots();
        let reports = self.calendar.slot_reports(&paths);
        let files = self
            .settings
            .effective
            .calendar_files
            .iter()
            .enumerate()
            .filter_map(|(slot, file)| {
                let (report, current) = reports[slot];
                let refusal = match paths[slot] {
                    CalendarPath::SameAs(earlier) => Some(Refusal::SameAs(earlier)),
                    CalendarPath::HexwayFolder => Some(Refusal::OwnFolder),
                    CalendarPath::NotLocal => Some(Refusal::NotLocal),
                    CalendarPath::Read(_) if current => report.refused,
                    _ => None,
                };
                Some(CalendarFileLine {
                    slot,
                    name: calendar_file_name(file.as_ref()?),
                    state: file_state(report, current),
                    updated: report.updated,
                    left_out: report.left_out,
                    same_as: match refusal {
                        Some(Refusal::SameAs(earlier)) => Some(earlier),
                        _ => None,
                    },
                    own_folder: refusal == Some(Refusal::OwnFolder),
                    not_local: refusal == Some(Refusal::NotLocal),
                })
            })
            .collect();
        let zones = WindowsZones;
        CalendarModel {
            files,
            today: local_moment().map(|(now, _)| now.today),
            zones_known: self
                .settings
                .effective
                .world_clocks
                .iter()
                .map(|clock| clock.as_ref().is_none_or(|clock| zones.resolve(&clock.zone).is_some()))
                .collect(),
            player_names: self
                .settings
                .effective
                .media
                .hidden_apps
                .iter()
                .map(|app| self.name_player(app).0.as_str().to_owned())
                .collect(),
            tray: self.tray_lines(),
        }
    }

    /// The calendar's states changed: an open settings window shows them.
    pub(in crate::app::state) fn refresh_settings_calendar(&mut self) {
        if self.settings_app.instance.is_some() {
            self.refresh_settings_window();
        }
    }

    /// A calendar file was picked for `slot`: write it as one step.
    pub(in crate::app::state) fn commit_calendar_file(&mut self, slot: u8, path: String) {
        let label = Phrase::new(copy::STEP_FILE_CHOSEN).with("number", (slot + 1).to_string());
        let operations = vec![Edit::CalendarFile { slot, path }.operation()];
        self.commit_settings_change(label, operations, None, None);
    }

    /// Open the settings window on `page`.
    pub(in crate::app::state) fn open_settings_on(&mut self, page: Page) {
        self.open_settings(SettingsOpening::Requested);
        if let Some(instance) = self.settings_app.instance.as_mut() {
            instance.view.go_to(page);
            instance.handle.invalidate_all();
        }
    }
}
