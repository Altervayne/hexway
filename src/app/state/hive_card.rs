//! A hive's card, from a hover on its button: its name, how many of its
//! windows are open and what a click does, a row per member (open or not,
//! the one that comes to the front, the one Hexway cannot arrange, a
//! minimized one), its miniature on the screens connected now with each open
//! member live in its zone, and what can be done from here, opening the
//! installed app of a closed member among it. Like a window's preview it
//! never takes the focus.

// -- Crate Imports --
use super::AppState;
use super::hive_flyout_words::{
    BRING_FORWARD, CARD_ADMINISTRATOR, CARD_ALL_OPEN, CARD_DETAIL, CARD_LEAD, CARD_NOT_OPEN,
    CARD_OPEN_APP, CARD_OTHER_DESKTOP, CARD_PICK, CARD_SHIFT_KEEP, CARD_SHIFT_MINIMIZE, CARD_UNREADABLE,
    EDIT_HIVE, PUT_BACK, SAVE_ARRANGEMENT,
};
use super::hive_state::{candidates_of, expanded_path};
use super::hive_words::SUGGESTED_NAME;
use crate::app::windows::grouping::text_key;
use crate::config::{HiveMode, HiveRecord, ScreenBox, TileTarget};
use crate::locale::TextKey;
use crate::ui::copy::{HIVE_OPEN_OF, MODE_ON_TOP, MODE_ONLY_THIS, PREVIEW_MINIMIZED};
use crate::ui::{CardMiniature, CardZone, FlyoutRow, IconOf, MenuAction, button_face};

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
        // Each member's window while it is open on this desktop, which its
        // zone shows live.
        let windows: Vec<Option<u64>> = bound
            .iter()
            .map(|(_, at)| at.map(|at| &candidates[at]).filter(|candidate| candidate.listed))
            .map(|candidate| candidate.map(|candidate| candidate.window.bits() as u64))
            .collect();
        for (member, (_, at)) in hive.members.iter().zip(&bound) {
            let candidate = at.map(|at| &candidates[at]);
            let minimized = candidate.is_some_and(|candidate| {
                let entry = self.windows.model.entry_of(candidate.window);
                entry.is_some_and(|entry| entry.reading.flags.minimized)
            });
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
                Some(_) if minimized => Some(text(PREVIEW_MINIMIZED)),
                Some(_) => None,
            };
            rows.push(FlyoutRow::Member {
                icon: candidate
                    .map(|candidate| IconOf::Window {
                        bits: candidate.window.bits(),
                        process_id: candidate.window.process_id(),
                    })
                    .or_else(|| {
                        let of = app.map(|app| IconOf::App(app.parsing_name.clone()));
                        button_face(self.settings.session.store().start().app_icons(), of).0
                    }),
                initial: title.chars().next().unwrap_or('?'),
                title,
                open: candidate.is_some(),
                note,
            });
            let guessed = self.hives.guessed.contains(&(hive.id.clone(), member.id.clone()));
            if guessed && candidate.is_some() {
                rows.push(FlyoutRow::Action {
                    action: MenuAction::PickMember(member_key(&member.id)),
                    label: text(CARD_PICK),
                    note: None,
                    separated: false,
                    confirm: None,
                });
            }
        }
        rows.extend(self.hive_miniature(hive, &windows).map(FlyoutRow::Miniature));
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
        action(MenuAction::EditHive, EDIT_HIVE, false);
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

impl AppState {
    /// `hive`'s screens and its members' zones for its card, when it has an
    /// arrangement for the screens connected now; `windows` holds each
    /// member's window, by its place in the hive, while it shows live.
    fn hive_miniature(&self, hive: &HiveRecord, windows: &[Option<u64>]) -> Option<CardMiniature> {
        let line = self.hive_lines().into_iter().find(|line| line.id == hive.id)?;
        let screens: Vec<ScreenBox> = self
            .settings
            .screens
            .iter()
            .map(|screen| {
                let bounds = screen.monitor.bounds;
                ScreenBox {
                    left: bounds.left,
                    top: bounds.top,
                    right: bounds.right,
                    bottom: bounds.bottom,
                }
            })
            .collect();
        let zones: Vec<CardZone> = line
            .zones
            .iter()
            .filter_map(|zone| {
                let member = line.members.get(zone.member)?;
                let screen = self
                    .settings
                    .screens
                    .iter()
                    .position(|screen| screen.monitor.device_name.eq_ignore_ascii_case(&zone.screen))?;
                Some(CardZone {
                    screen,
                    rect: zone.rect.map(|part| (part * 10_000.0).round() as u16),
                    title: member.title.clone(),
                    open: member.open,
                    lead: member.lead,
                    window: windows.get(zone.member).copied().flatten(),
                })
            })
            .collect();
        (!zones.is_empty()).then_some(CardMiniature { screens, zones })
    }
}

/// The key a member's "Open" row names it by, within its hive.
pub(super) fn member_key(id: &str) -> u64 {
    text_key(id)
}
