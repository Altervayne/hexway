//! A hive's card, from a hover on its button: its name, how many of its
//! windows are open and what a click does, a row per member (open or not,
//! the one that comes to the front, the one Hexway cannot arrange), and what
//! can be done from here, opening the installed app of a closed member
//! among it. Like a window's preview it never takes the focus.

// -- Crate Imports --
use super::AppState;
use super::hive_flyout_words::{
    BRING_FORWARD, CARD_ADMINISTRATOR, CARD_ALL_OPEN, CARD_DETAIL, CARD_EDIT, CARD_LEAD,
    CARD_NOT_OPEN, CARD_OPEN_APP, CARD_OTHER_DESKTOP, CARD_SHIFT_KEEP, CARD_SHIFT_MINIMIZE,
    CARD_UNREADABLE, PUT_BACK, SAVE_ARRANGEMENT,
};
use super::hive_state::{candidates_of, expanded_path};
use super::hive_words::SUGGESTED_NAME;
use crate::app::windows::grouping::text_key;
use crate::config::{HiveMode, HiveRecord, TileTarget};
use crate::locale::TextKey;
use crate::ui::copy::{HIVE_OPEN_OF, MODE_ON_TOP, MODE_ONLY_THIS};
use crate::ui::{FlyoutRow, IconOf, MenuAction};

impl AppState {
    /// The rows of `hive`'s card.
    pub(super) fn hive_card_rows(&self, hive: &HiveRecord) -> Vec<FlyoutRow> {
        let candidates = candidates_of(&self.windows.model);
        let bound = self
            .hives
            .bindings
            .tentative(hive, &candidates, &expanded_path);
        let lead = hive.lead_member().map(|member| member.id.clone());
        let mode = hive.mode_or(self.settings.effective.hives.default_mode);
        let usable = hive
            .members
            .iter()
            .filter(|member| member.is_usable())
            .count();
        let open = bound.iter().filter(|(_, at)| at.is_some()).count();
        let catalog = self.catalog();
        let text = |key| catalog.text(key).to_owned();
        let mode_text = catalog.text(match mode {
            HiveMode::OnlyThis => MODE_ONLY_THIS,
            HiveMode::OnTop => MODE_ON_TOP,
        });
        let count = if open == usable {
            catalog.count(CARD_ALL_OPEN, usable, [])
        } else {
            catalog.count(HIVE_OPEN_OF, open, [&usable.to_string()])
        };
        let mut rows = vec![FlyoutRow::Heading {
            text: hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned(),
            detail: catalog.fill(CARD_DETAIL, [&count, mode_text]),
        }];
        for (member, (_, at)) in hive.members.iter().zip(&bound) {
            let candidate = at.map(|at| &candidates[at]);
            let app = member
                .app
                .as_deref()
                .and_then(|name| self.windows.lookup.app_named(name));
            let title = match candidate {
                Some(candidate) => candidate.facts.title.to_owned(),
                None => app.map_or_else(|| member.id.clone(), |app| app.display_name.clone()),
            };
            let note = match candidate {
                _ if !member.is_usable() => Some(text(CARD_UNREADABLE)),
                None => Some(text(CARD_NOT_OPEN)),
                Some(candidate) if !candidate.listed => Some(text(CARD_OTHER_DESKTOP)),
                Some(candidate) if self.windows.refused.contains(&candidate.window) => {
                    Some(text(CARD_ADMINISTRATOR))
                }
                Some(_) if lead.as_deref() == Some(member.id.as_str()) => Some(text(CARD_LEAD)),
                Some(_) => None,
            };
            rows.push(FlyoutRow::Member {
                icon: candidate
                    .map(|candidate| IconOf::Window {
                        bits: candidate.window.bits(),
                        process_id: candidate.window.process_id(),
                    })
                    .or_else(|| app.map(|app| IconOf::App(app.parsing_name.clone()))),
                initial: title.chars().next().unwrap_or('?'),
                title,
                open: candidate.is_some(),
                note,
            });
        }
        for (member, (_, at)) in hive.members.iter().zip(&bound) {
            let installed = member
                .app
                .as_deref()
                .filter(|_| at.is_none() && member.is_usable())
                .and_then(|name| self.apps.app_name(name));
            if let Some(name) = installed {
                rows.push(FlyoutRow::Action {
                    action: MenuAction::OpenMember(member_key(&member.id)),
                    label: catalog.fill(CARD_OPEN_APP, [&name]),
                    note: None,
                    separated: false,
                    confirm: None,
                });
            }
        }
        rows.push(FlyoutRow::Note {
            text: match mode {
                HiveMode::OnlyThis => text(CARD_SHIFT_KEEP),
                HiveMode::OnTop => text(CARD_SHIFT_MINIMIZE),
            },
        });
        let mut action = |action: MenuAction, label: TextKey, separated: bool| {
            rows.push(FlyoutRow::Action {
                action,
                label: text(label),
                note: None,
                separated,
                confirm: None,
            });
        };
        let changed =
            open > 0 && self.hive_changed(hive, &bound, &candidates, &self.hive_screens());
        action(MenuAction::BringForward, BRING_FORWARD, true);
        if !self.hives.put_back.is_empty() {
            action(MenuAction::PutBack, PUT_BACK, false);
        }
        if changed {
            action(MenuAction::SaveArrangement, SAVE_ARRANGEMENT, false);
        }
        action(MenuAction::EditHive, CARD_EDIT, false);
        rows
    }

    /// Open the installed app of `hive`'s member whose key is `key`, plain:
    /// an installed app needs no trust, and nothing says which document it
    /// had.
    pub(super) fn open_member_app(&mut self, hive: &HiveRecord, key: u64) {
        let Some(name) = hive
            .members
            .iter()
            .find(|member| member_key(&member.id) == key)
            .and_then(|member| member.app.clone())
        else {
            return;
        };
        let Some(label) = self.apps.app_name(&name) else {
            return;
        };
        if let Some(request) = self.request_for(&TileTarget::App(name)) {
            self.request_launch(&label, request);
        }
    }
}

/// The key a member's "Open" row names it by, within its hive.
fn member_key(id: &str) -> u64 {
    text_key(id)
}
