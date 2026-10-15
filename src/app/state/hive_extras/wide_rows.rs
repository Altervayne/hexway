//! A hive's member rows on a Wide bar: its cell folds them out and back, one
//! row per member that can be read, in order. An open member's row brings
//! that window forward; a closed one's opens its app as "New window" would,
//! its own program and no arguments. Bars that are not Wide never show them.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_state::expanded_path;
use crate::app::hives::binding::Candidate;
use crate::app::windows::grouping::text_key;
use crate::config::HiveRecord;
use crate::ui::{IconOf, MemberRow, WindowChild, WindowSlot};

/// The hives whose member rows are folded out, by id.
#[derive(Default)]
pub(in crate::app::state) struct WideHives {
    expanded: Vec<String>,
}

/// The key of a member's row: never a slot's key.
pub(in crate::app::state) fn member_row_key(hive: &str, member: &str) -> u64 {
    text_key(&format!("member-row:{hive}:{member}"))
}

impl AppState {
    /// `hive`'s member rows when they are folded out, bound among
    /// `candidates`.
    pub(in crate::app::state) fn hive_member_rows(
        &self,
        hive: &HiveRecord,
        candidates: &[Candidate<'_>],
    ) -> Vec<WindowChild> {
        if !self.hives.wide.expanded.contains(&hive.id) {
            return Vec::new();
        }
        let bound = self.hives.bindings.tentative(hive, candidates, &expanded_path);
        let in_front = self.windows.model.active().map(|entry| entry.bits());
        hive.members
            .iter()
            .zip(&bound)
            .filter(|(member, _)| member.is_usable())
            .map(|(member, (_, at))| {
                let candidate = at.map(|at| &candidates[at]);
                let app = member.app.as_deref().and_then(|name| self.windows.lookup.app_named(name));
                let title = match candidate {
                    Some(candidate) => candidate.facts.title.to_owned(),
                    None => app.map_or_else(|| member.id.clone(), |app| app.display_name.clone()),
                };
                let icon = app.map(|app| IconOf::App(app.parsing_name.clone()));
                let window = candidate.map(|candidate| candidate.window.bits());
                WindowChild {
                    key: member_row_key(&hive.id, &member.id),
                    window,
                    active: window.is_some() && window == in_front,
                    member: Some(MemberRow {
                        icon,
                        initial: title.chars().next().unwrap_or('?'),
                        color: hive.appearance.color.clone(),
                    }),
                    title,
                    badge: window.map_or_else(Default::default, |bits| self.window_badge(bits)),
                    hung: window.and_then(|bits| self.windows.model.entry(bits)).is_some_and(|entry| entry.reading.flags.hung),
                }
            })
            .collect()
    }

    /// Fold the member rows of the hive on `key` out, or back.
    pub(in crate::app::state) fn toggle_hive_rows(&mut self, key: u64) {
        let Some(hive) = self.hive_of_key(key) else {
            return;
        };
        let expanded = &mut self.hives.wide.expanded;
        match expanded.iter().position(|id| *id == hive.id) {
            Some(at) => {
                expanded.remove(at);
            }
            None => expanded.push(hive.id),
        }
        self.refresh_window_lists();
    }

    /// A click on a member's row: an open one's window comes forward, a
    /// closed one's app opens.
    pub(in crate::app::state) fn on_member_row_click(&mut self, hive: u64, window: Option<isize>, row: u64) {
        let Some(record) = self.hive_of_key(hive) else {
            return;
        };
        self.close_flyout(false);
        match window {
            Some(window) => self.activate_window(window, Some(hive)),
            None => {
                let member = record
                    .members
                    .iter()
                    .find(|member| member_row_key(&record.id, &member.id) == row)
                    .map(|member| super::super::hive_card::member_key(&member.id));
                if let Some(member) = member {
                    self.open_member_app(&record, member);
                }
            }
        }
    }
}

/// A hive's slot as a bar shows it: its member rows only on a Wide bar.
pub(in crate::app::state) fn narrowed(slot: &WindowSlot, wide: bool) -> WindowSlot {
    let mut slot = slot.clone();
    if !wide {
        slot.children.clear();
    }
    slot
}
