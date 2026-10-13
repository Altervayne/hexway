//! What the status rows' lines do: Choose file... and Add file... ask the
//! application for the Open dialog over a slot, Remove takes a file or a
//! world clock out as one step, and "On the bar"'s checkboxes and moves edit
//! the main screen's bar, its lists copied first when it has none of its
//! own, through the same change every screen's bar makes.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::outcome::{SettingsAction, SettingsOutcome, StepRow};
use super::super::pages::Page;
use super::super::rows::RowId;
use super::super::target::Target;
use super::{ORDERED, module_name};
use crate::config::{
    BarEdit, BarKey, BarLineup, BarModule, BarZone, CALENDAR_FILE_SLOTS, Edit, SettingKey, WORLD_CLOCK_SLOTS,
};
use crate::ui::copy::{Phrase, world_clock_name};

impl SettingsView {
    /// Activate a status row's target; `None` for any other target.
    pub(in crate::ui) fn status_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        let page = match target {
            Target::Button(RowId::CalendarPage) => Some(Page::Calendar),
            Target::Button(RowId::QuickSettingsPage) => Some(Page::QuickSettings),
            Target::Button(RowId::TrayPage) => Some(Page::Tray),
            Target::Button(RowId::CalendarBack | RowId::QuickSettingsBack | RowId::TrayBack) => Some(Page::Bar),
            _ => None,
        };
        if let Some(page) = page {
            self.go_to(page);
            return Some(SettingsOutcome::redraw(true));
        }
        if target == Target::Toggle(RowId::MediaControls) {
            let line = self.bar_order().iter().position(|(module, _)| *module == BarModule::Media)?;
            return Some(self.on_the_bar(line, 0));
        }
        let Target::Line(id, code) = target else {
            return None;
        };
        let (line, action) = (code / 4, code % 4);
        let act = SettingsOutcome::action;
        Some(match id {
            RowId::CalendarFiles if action == 2 => match self.free_calendar_slot() {
                Some(slot) => act(SettingsAction::PickCalendarFile(slot as u8)),
                None => SettingsOutcome::unchanged(),
            },
            RowId::CalendarFiles => {
                let Some(slot) = self.model.calendar.files.get(line).map(|file| file.slot) else {
                    return Some(SettingsOutcome::unchanged());
                };
                if action == 0 {
                    act(SettingsAction::PickCalendarFile(slot as u8))
                } else {
                    let number = (slot + 1).to_string();
                    act(SettingsAction::ResetKeys {
                        label: Phrase::new(copy::STEP_FILE_REMOVED).with("number", number),
                        keys: vec![SettingKey::CalendarFile(slot as u8)],
                    })
                }
            }
            RowId::WorldClocks => {
                let clocks: Vec<(usize, &crate::config::WorldClock)> = self
                    .model
                    .settings
                    .world_clocks
                    .iter()
                    .enumerate()
                    .filter_map(|(slot, clock)| Some((slot, clock.as_ref()?)))
                    .collect();
                let Some((slot, clock)) = clocks.get(line) else {
                    return Some(SettingsOutcome::unchanged());
                };
                let place = world_clock_name(clock.label.as_deref(), &clock.zone, self.catalog);
                let slot = *slot as u8;
                act(SettingsAction::ResetKeys {
                    label: Phrase::new(copy::STEP_WORLD_REMOVED).with("place", place),
                    keys: vec![SettingKey::WorldZone(slot), SettingKey::WorldLabel(slot)],
                })
            }
            RowId::WorldCities => self.add_world_city(line),
            RowId::OnTheBar => self.on_the_bar(line, action),
            RowId::HiddenPlayers => self.show_player_again(line),
            RowId::TrayIcons => match self.model.calendar.tray.get(line) {
                Some(icon) => act(SettingsAction::MoveTrayIcon { id: icon.id, to_bar: !icon.on_bar }),
                None => SettingsOutcome::unchanged(),
            },
            _ => return None,
        })
    }

    /// The first calendar slot neither set nor locked.
    pub(super) fn free_calendar_slot(&self) -> Option<usize> {
        let settings = &self.model.settings;
        (0..CALENDAR_FILE_SLOTS).find(|slot| {
            settings.calendar_files[*slot].is_none()
                && settings.lock(SettingKey::CalendarFile(*slot as u8)).is_none()
        })
    }

    /// The first world clock slot neither set nor locked.
    pub(super) fn free_world_slot(&self) -> Option<usize> {
        let settings = &self.model.settings;
        (0..WORLD_CLOCK_SLOTS).find(|slot| {
            settings.world_clocks[*slot].is_none()
                && settings.lock(SettingKey::WorldZone(*slot as u8)).is_none()
        })
    }

    /// The media controls, then the main screen's end modules in the order
    /// its bar draws them, shown ones first, each with whether it shows.
    pub(super) fn bar_order(&self) -> Vec<(BarModule, bool)> {
        let lineup = main_lineup(&self.model);
        let mut order: Vec<(BarModule, bool)> = vec![(BarModule::Media, lineup.contains(BarModule::Media))];
        order.extend(
            lineup
                .zone(BarZone::End)
                .iter()
                .filter(|module| ORDERED.contains(module) && *module != BarModule::Media)
                .map(|module| (module, true)),
        );
        for module in ORDERED {
            if !order.iter().any(|(listed, _)| *listed == module) {
                order.push((module, lineup.contains(module)));
            }
        }
        order
    }

    /// Whether `module` is the date while the clock shows: it draws inside
    /// the clock and moves with it.
    pub(super) fn moves_with_clock(order: &[(BarModule, bool)], module: BarModule) -> bool {
        module == BarModule::Date && order.iter().any(|(listed, shown)| *listed == BarModule::Clock && *shown)
    }

    /// A checkbox or a move on "On the bar"'s line `line`.
    fn on_the_bar(&mut self, line: usize, action: usize) -> SettingsOutcome {
        let Some((module, shown)) = self.bar_order().get(line).copied() else {
            return SettingsOutcome::unchanged();
        };
        let Some(main) = self.model.screens.iter().find(|screen| screen.bar.is_main) else {
            return SettingsOutcome::unchanged();
        };
        if let Some(lock) = self.model.settings.screen_lock(BarKey::Zones, &main.device_name) {
            let reason = Phrase::new(copy::SET_IN_CONFIG_BY_LINE).with("line", lock.text());
            self.note = Some((RowId::OnTheBar, reason));
            return SettingsOutcome::redraw(true);
        }
        if action > 0 && (Self::moves_with_clock(&self.bar_order(), module) || module == BarModule::Media) {
            return SettingsOutcome::unchanged();
        }
        let name = module_name(module);
        let (edit, step) = match action {
            0 if shown => (BarEdit::Module(module, false), copy::STEP_MODULE_HIDDEN),
            0 => (BarEdit::Module(module, true), copy::STEP_MODULE_SHOWN),
            1 => (BarEdit::MoveModule(module, false), copy::STEP_MODULE_UP),
            _ => (BarEdit::MoveModule(module, true), copy::STEP_MODULE_DOWN),
        };
        self.note = None;
        SettingsOutcome::action(SettingsAction::ScreenEdit {
            device_name: main.device_name.clone(),
            edit,
            label: Phrase::new(step).with_copy("module", name),
            coalesce: Some(StepRow(RowId::OnTheBar)),
        })
    }
}

impl SettingsView {
    /// Bring the hidden player of line `line` back onto the bar, as one step.
    fn show_player_again(&mut self, line: usize) -> SettingsOutcome {
        let mut hidden = self.model.settings.media.hidden_apps.clone();
        if line >= hidden.len() {
            return SettingsOutcome::unchanged();
        }
        let app = hidden.remove(line);
        let name = self.model.calendar.player_names.get(line).cloned().unwrap_or(app);
        let label = Phrase::new(copy::STEP_PLAYER_SHOWN).with("app", name);
        self.commit_edits((vec![Edit::MediaHidden(hidden)], label), Some(RowId::HiddenPlayers))
    }
}

/// The main screen's bar's lineup, or the first bar's.
fn main_lineup(model: &super::super::SettingsModel) -> BarLineup {
    model
        .screens
        .iter()
        .find(|line| line.bar.is_main)
        .map(|line| line.bar.lineup)
        .unwrap_or_else(|| model.settings.screen_bars.first().map(|bar| bar.lineup).unwrap_or_default())
}

/// Whether the main screen's bar shows `module`.
pub(in crate::ui) fn main_shows(model: &super::super::SettingsModel, module: BarModule) -> bool {
    main_lineup(model).contains(module)
}
