//! The hive editor's side in the application: each hive as the editor
//! shows it (its members as bound now, which one leads, and its arrangement
//! for the screens connected now), "Edit hive..." opening it in Settings,
//! and every change it asks for made as a step of the bar's history through
//! the shipped hive edits, so the chip's Undo walks it back.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_state::{candidates_of, expanded_path};
use super::super::hive_words::{HISTORY_EDIT, HISTORY_REMOVE, REMOVED, SAVED, SUGGESTED_NAME, hive_phrase};
use super::super::settings_lifecycle::SettingsOpening;
use crate::config::{HiveRecord, choose_arrangement, remove_from_hive, set_hive_lead, set_hive_mode};
use crate::platform::WindowHandle;
use crate::ui::copy::Phrase;
use crate::ui::{HiveAction, HiveLine, HiveZone, MemberLine};

impl AppState {
    /// Every hive as the editor shows it.
    pub(in crate::app::state) fn hive_lines(&self) -> Vec<HiveLine> {
        let candidates = candidates_of(&self.windows.model);
        let connected: Vec<String> = self
            .settings
            .screens
            .iter()
            .filter_map(|screen| screen.record.clone())
            .collect();
        let unnamed = self.catalog().text(SUGGESTED_NAME);
        self.settings
            .session
            .store()
            .hives()
            .iter()
            .map(|hive| {
                let bound = self.hives.bindings.tentative(hive, &candidates, &expanded_path);
                let lead = hive.lead_member().map(|member| member.id.clone());
                let members = hive
                    .members
                    .iter()
                    .zip(&bound)
                    .map(|(member, (_, at))| {
                        let candidate = at.map(|at| &candidates[at]);
                        let app = member.app.as_deref().and_then(|name| self.windows.lookup.app_named(name));
                        let title = match candidate {
                            Some(candidate) => candidate.facts.title.to_owned(),
                            None => app.map_or_else(|| member.id.clone(), |app| app.display_name.clone()),
                        };
                        MemberLine {
                            id: member.id.clone(),
                            title,
                            open: candidate.is_some(),
                            lead: lead.as_deref() == Some(member.id.as_str()),
                        }
                    })
                    .collect();
                HiveLine {
                    id: hive.id.clone(),
                    name: hive.name_or(unnamed).to_owned(),
                    colour: hive.appearance.color.clone(),
                    mode: hive.mode,
                    members,
                    zones: self.hive_zones(hive, &connected),
                }
            })
            .collect()
    }

    /// Where `hive`'s members go on the screens connected now, by the
    /// arrangement a click would use.
    fn hive_zones(&self, hive: &HiveRecord, connected: &[String]) -> Vec<HiveZone> {
        let Some(arrangement) = choose_arrangement(&hive.arrangements, connected) else {
            return Vec::new();
        };
        arrangement
            .placements
            .iter()
            .filter_map(|placement| {
                let member = hive.members.iter().position(|member| member.id == placement.member)?;
                let screen = self
                    .settings
                    .screens
                    .iter()
                    .find(|screen| screen.record.as_deref() == Some(placement.screen.as_str()))?;
                let fraction = |value: u16| f32::from(value) / 10_000.0;
                let rect = placement.rect;
                Some(HiveZone {
                    member,
                    screen: screen.monitor.device_name.clone(),
                    rect: [
                        fraction(rect.left),
                        fraction(rect.top),
                        fraction(rect.width),
                        fraction(rect.height),
                    ],
                })
            })
            .collect()
    }

    /// "Edit hive...": Settings opens on the Hives page with `hive` open.
    pub(in crate::app::state) fn edit_hive_in_settings(&mut self, bar: WindowHandle, hive: &HiveRecord) {
        self.close_flyout(true);
        self.open_settings(SettingsOpening::FromBar(bar));
        let id = hive.id.clone();
        self.with_view(|view| view.open_hive(&id));
    }

    /// Make the change the hive editor asked for.
    pub(in crate::app::state) fn act_on_hive_editor(&mut self, action: HiveAction) {
        let id = match &action {
            HiveAction::Rename { id, .. }
            | HiveAction::Colour { id, .. }
            | HiveAction::Mode { id, .. }
            | HiveAction::Lead { id, .. }
            | HiveAction::Remove { id, .. } => id.clone(),
            HiveAction::SaveArrangement(id) | HiveAction::BringForward(id) | HiveAction::Delete(id) => {
                id.clone()
            }
        };
        let Some(hive) = self
            .settings
            .session
            .store()
            .hives()
            .iter()
            .find(|hive| hive.id == id)
            .cloned()
        else {
            return;
        };
        let name = hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned();
        let saved = || Phrase::new(SAVED).with("hive", name.trim().to_owned());
        match action {
            HiveAction::Rename { name, .. } => {
                self.apply_hive_look(&hive, &name, hive.appearance.color.as_deref(), None);
            }
            HiveAction::Colour { colour, .. } => self.apply_hive_look(&hive, &name, Some(&colour), None),
            HiveAction::Mode { mode, .. } => {
                self.commit_hive_edit(HISTORY_EDIT, &set_hive_mode(&hive, mode), saved());
            }
            HiveAction::Lead { member, .. } => {
                self.commit_hive_edit(HISTORY_EDIT, &set_hive_lead(&hive, &member), saved());
            }
            HiveAction::Remove { member, .. } => {
                let title = self
                    .hive_lines()
                    .into_iter()
                    .find(|line| line.id == hive.id)
                    .and_then(|line| line.members.into_iter().find(|line| line.id == member))
                    .map(|line| line.title)
                    .unwrap_or_default();
                let line = Phrase::new(REMOVED)
                    .with("window", title)
                    .with_phrase("hive", hive_phrase(hive.name.as_deref()));
                self.commit_hive_edit(HISTORY_REMOVE, &remove_from_hive(&hive, &member), line);
            }
            HiveAction::SaveArrangement(_) => self.save_hive_arrangement(&hive),
            HiveAction::BringForward(_) => {
                let mode = hive.mode_or(self.settings.effective.hives.default_mode);
                self.bring_hive_forward_from(None, &hive, mode);
            }
            HiveAction::Delete(_) => self.delete_hive_record(&hive),
        }
        self.refresh_settings_window();
    }
}
