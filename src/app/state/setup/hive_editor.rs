//! The hive editor's side in the application: each hive as the editor
//! shows it (its mark, its members as bound now with the lead first, its
//! arrangement for the screens connected now, and the routine that reopens
//! its closed windows), "Edit hive..." opening it in the editor window, and
//! every change it asks for made as a step of the bar's history through the
//! shipped hive edits, so the chip's Undo walks it back.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_state::{candidates_of, hive_key};
use super::super::hive_view::hive_mark;
use super::super::hive_words::{HISTORY_EDIT, HISTORY_REMOVE, REMOVED, SAVED, SUGGESTED_NAME, hive_phrase};
use super::super::settings_lifecycle::SettingsOpening;
use crate::config::{
    HiveRecord, choose_arrangement, remove_from_hive, set_hive_lead, set_hive_mode, set_hive_rebuild,
};
use crate::platform::WindowHandle;
use crate::ui::copy::Phrase;
use crate::ui::{HiveAction, HiveLine, HiveZone, MemberLine, MenuAction, RecordOpen, RecordRequest, hive_monograms};

impl AppState {
    /// Every hive as the editor shows it.
    pub(in crate::app::state) fn hive_lines(&self) -> Vec<HiveLine> {
        let candidates = candidates_of(&self.windows.model, &self.windows.net);
        let connected: Vec<String> = self
            .settings
            .screens
            .iter()
            .filter_map(|screen| screen.record.clone())
            .collect();
        let unnamed = self.catalog().text(SUGGESTED_NAME);
        let hives = self.settings.session.store().hives();
        let names: Vec<&str> = hives.iter().map(|hive| hive.name_or(unnamed)).collect();
        hives
            .iter()
            .zip(hive_monograms(&names))
            .map(|(hive, monogram)| {
                let bound = self.hive_bound(hive, &candidates);
                let lead = hive.lead_member().map(|member| member.id.clone());
                let mut members: Vec<MemberLine> = hive
                    .members
                    .iter()
                    .zip(&bound)
                    .map(|(member, (_, at))| {
                        let candidate = at.map(|at| &candidates[at]);
                        let title = self.member_title(hive, member, candidate);
                        MemberLine {
                            id: member.id.clone(),
                            title,
                            name: member.name.clone(),
                            label: self.unnamed_label_of(hive, member),
                            open: candidate.is_some(),
                            lead: lead.as_deref() == Some(member.id.as_str()),
                            window: candidate.map(|candidate| candidate.window.bits()),
                            no_step: candidate.is_none() && self.no_rebuild_step(hive, member),
                        }
                    })
                    .collect();
                let mut zones = self.hive_zones(hive, &connected);
                lead_first(&mut members, &mut zones);
                let (_, monogram, glyph) = hive_mark(hive, monogram);
                HiveLine {
                    id: hive.id.clone(),
                    name: hive.name_or(unnamed).to_owned(),
                    colour: hive.appearance.color.clone(),
                    monogram,
                    glyph,
                    mode: hive.mode,
                    members,
                    arranged_elsewhere: zones.is_empty() && !hive.arrangements.is_empty(),
                    zones,
                    rebuild: hive.rebuild.as_ref().map(|routine| format!("routine.{routine}")),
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

    /// "Edit hive...": the editor window opens on `hive`, on the screen of
    /// the bar asked from.
    pub(in crate::app::state) fn edit_hive_in_window(&mut self, bar: WindowHandle, hive: &HiveRecord) {
        self.close_flyout(true);
        let request = RecordRequest::of(RecordOpen::Hive(hive.id.clone()));
        self.open_record_window(request, SettingsOpening::FromBar(bar));
    }

    /// Make the change the hive editor asked for.
    pub(in crate::app::state) fn act_on_hive_editor(&mut self, action: HiveAction) {
        let id = match &action {
            HiveAction::Rename { id, .. }
            | HiveAction::Colour { id, .. }
            | HiveAction::Mode { id, .. }
            | HiveAction::Lead { id, .. }
            | HiveAction::Remove { id, .. }
            | HiveAction::RenameMember { id, .. }
            | HiveAction::AddWindow { id, .. }
            | HiveAction::Rebuild { id, .. } => id.clone(),
            HiveAction::SaveArrangement(id)
            | HiveAction::BringForward(id)
            | HiveAction::Delete(id)
            | HiveAction::Icon(id) => id.clone(),
        };
        let Some(hive) = self.settings.session.store().hives().iter().find(|hive| hive.id == id).cloned() else {
            return;
        };
        let name = hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned();
        let saved = || Phrase::new(SAVED).with("hive", name.trim().to_owned());
        let newest = self.windows.bar_history.newest_serial();
        let line = match action {
            HiveAction::Rename { name, .. } => {
                self.apply_hive_look(&hive, &name, hive.appearance.color.as_deref(), None);
                None
            }
            HiveAction::Colour { colour, .. } => {
                self.apply_hive_look(&hive, &name, Some(&colour), None);
                None
            }
            HiveAction::Mode { mode, .. } => self.hive_step(HISTORY_EDIT, &set_hive_mode(&hive, mode), saved()),
            HiveAction::Lead { member, .. } => self.hive_step(HISTORY_EDIT, &set_hive_lead(&hive, &member), saved()),
            HiveAction::Rebuild { routine, .. } => {
                let routine = routine.as_deref().and_then(|section| section.strip_prefix("routine."));
                self.hive_step(HISTORY_EDIT, &set_hive_rebuild(&hive, routine), saved())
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
                self.hive_step(HISTORY_REMOVE, &remove_from_hive(&hive, &member), line)
            }
            HiveAction::RenameMember { member, name, .. } => {
                self.rename_member(&hive, &member, &name);
                None
            }
            HiveAction::AddWindow { window, process, .. } => {
                self.change_membership(MenuAction::AddToHive { hive: hive_key(&hive.id), window, process });
                None
            }
            HiveAction::Icon(_) => {
                self.pick_hive_icon(&hive.id);
                None
            }
            HiveAction::SaveArrangement(_) => {
                self.save_hive_arrangement(&hive);
                None
            }
            HiveAction::BringForward(_) => {
                let mode = hive.mode_or(self.settings.effective.hives.default_mode);
                self.bring_hive_forward_from(None, &hive, mode);
                None
            }
            HiveAction::Delete(_) => {
                self.delete_hive_record(&hive);
                // Deleted, the window closes; the bar's line says it, with
                // its Undo.
                if !self.settings.session.store().hives().iter().any(|held| held.id == hive.id) {
                    self.close_record_window();
                    return;
                }
                None
            }
        };
        self.refresh_settings_window();
        // A change made from the editor window says so there too, with the
        // Undo of the bar's step it made.
        let serial = self.windows.bar_history.newest_serial().filter(|serial| Some(*serial) != newest);
        if let (Some(line), Some(serial)) = (line, serial) {
            self.announce_in_settings(line, Some(serial));
        }
    }

    /// Commit a hive edit as a step of the bar's history, and hand back the
    /// line it said.
    fn hive_step(&mut self, label: crate::locale::TextKey, operations: &[crate::config::StoreOperation], line: Phrase) -> Option<Phrase> {
        self.commit_hive_edit(label, operations, line.clone()).then_some(line)
    }
}

/// The lead first in the editor's list, the others in the hive's order; a
/// zone keeps naming its own member.
fn lead_first(members: &mut [MemberLine], zones: &mut [HiveZone]) {
    let Some(lead) = members.iter().position(|member| member.lead) else {
        return;
    };
    members[..=lead].rotate_right(1);
    for zone in zones {
        zone.member = match zone.member {
            member if member == lead => 0,
            member if member < lead => member + 1,
            member => member,
        };
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::lead_first;
    use crate::ui::{HiveZone, MemberLine};

    #[test]
    fn the_lead_lists_first_and_each_zone_keeps_its_member() {
        let member = |id: &str, lead: bool| MemberLine {
            id: id.to_owned(),
            title: id.to_owned(),
            open: true,
            lead,
            ..MemberLine::default()
        };
        let zone = |member: usize| HiveZone {
            member,
            screen: String::new(),
            rect: [0.0; 4],
        };
        let mut members = vec![member("notes", false), member("chat", false), member("mail", true)];
        let mut zones = vec![zone(0), zone(2), zone(1)];
        lead_first(&mut members, &mut zones);
        let ids: Vec<&str> = members.iter().map(|member| member.id.as_str()).collect();
        assert_eq!(ids, ["mail", "notes", "chat"]);
        let named: Vec<&str> = zones.iter().map(|zone| members[zone.member].id.as_str()).collect();
        assert_eq!(named, ["notes", "mail", "chat"]);
    }
}
