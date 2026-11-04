//! A window menu's hive rows, and what "Add to" does. The menu makes a hive
//! of the window or of the open windows; for each hive, a window bound to one
//! of its members live is taken out, named or edited there, and any other is
//! added. After a restart every binding is a guess, so "Add to" on a window
//! a member of its app could stand for binds the window to that member,
//! memory only, and says so; only when every member of that app is bound
//! live elsewhere is a new member written. A grouped button's rows act on its
//! window that is not bound live, never taking the group out.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_flyout_words::{
    ADD_TO, CANNOT_MOVE, EDIT_NAMED, FROM_OPEN_WINDOWS, FROM_THIS_WINDOW, NAME_IN, REMOVE_FROM,
};
use super::super::hive_menu::action;
use super::super::hive_state::{candidates_of, expanded_path, hive_key};
use super::super::hive_words::{BOUND, SUGGESTED_NAME, hive_phrase};
use super::super::settings_lifecycle::SettingsOpening;
use crate::app::hives::binding::member_matches;
use crate::app::hives::nearest_place::same_app;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::matcher::WindowFacts;
use crate::config::{HiveMember, HiveRecord};
use crate::platform::WindowHandle;
use crate::ui::copy::Phrase;
use crate::ui::{FlyoutRow, MenuAction, RecordOpen, RecordRequest};

/// The most hives a window's menu offers to add it to.
const MOST_HIVES_LISTED: usize = 6;

/// What a window's menu offers for one hive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HiveOffer {
    /// Add the button's window at this place, the first not bound live.
    Add(usize),
    /// Take out, or name, the button's one window, bound live.
    TakeOut,
    /// Every window of a group is bound live: only the way to the editor.
    EditOnly,
}

/// What the menu offers given whether each of the button's windows, most
/// recent first, is bound to the hive live: a group is never taken out.
fn hive_offer(live: &[bool]) -> HiveOffer {
    match live.iter().position(|bound| !bound) {
        Some(at) => HiveOffer::Add(at),
        None if live.len() == 1 => HiveOffer::TakeOut,
        None => HiveOffer::EditOnly,
    }
}

/// The member "Add to" binds a window to: the guess's own when it is among
/// the `free` members of the window's app, else the first of them; none
/// when every one is bound live elsewhere, and a new member is written.
fn member_for_add<'member>(guess: Option<&'member str>, free: &[&'member str]) -> Option<&'member str> {
    guess.filter(|member| free.contains(member)).or_else(|| free.first().copied())
}

/// The members of `members` a window "Add to" may bind to: usable, of the
/// app of the window `facts` describes, whose rule takes that window, and
/// not bound live elsewhere (`live`).
fn free_members<'member>(
    members: &'member [HiveMember],
    facts: &WindowFacts<'_>,
    expand: &dyn Fn(&str) -> String,
    live: &dyn Fn(&HiveMember) -> bool,
) -> Vec<&'member str> {
    members
        .iter()
        .filter(|member| member.is_usable() && same_app(member, facts) && member_matches(member, facts, expand))
        .filter(|member| !live(member))
        .map(|member| member.id.as_str())
        .collect()
}

impl AppState {
    /// The hive rows of a window's menu for `slot`.
    pub(in crate::app::state) fn hive_rows_for(&self, slot: &ListSlot) -> Vec<FlyoutRow> {
        let Some(front) = self.slot_window(slot).and_then(|bits| self.windows.model.entry(bits)).map(|entry| entry.window())
        else {
            return Vec::new();
        };
        let catalog = self.catalog();
        let note_for = |bits: isize| {
            let refused = self.windows.refused.iter().any(|window| window.bits() == bits);
            refused.then(|| catalog.text(CANNOT_MOVE).to_owned())
        };
        let mut rows = vec![
            action(MenuAction::NewHiveFromWindow, catalog.text(FROM_THIS_WINDOW), note_for(front.bits()), true),
            action(MenuAction::NewHiveFromOpen, catalog.text(FROM_OPEN_WINDOWS), None, false),
        ];
        let candidates = self.hive_candidates();
        let mut windows: Vec<_> = slot.windows.iter().filter_map(|bits| self.windows.model.entry(*bits)).collect();
        windows.sort_by_key(|entry| std::cmp::Reverse(entry.last_active));
        for hive in self.settings.session.store().hives().iter().take(MOST_HIVES_LISTED) {
            let live = |bits: isize| {
                let candidate = candidates.iter().find(|candidate| candidate.window.bits() == bits)?;
                self.hives.bindings.live_member(&hive.id, candidate)
            };
            let key = hive_key(&hive.id);
            let name = hive.name_or(catalog.text(SUGGESTED_NAME));
            let bound: Vec<bool> = windows.iter().map(|entry| live(entry.bits()).is_some()).collect();
            let offer = hive_offer(&bound);
            match offer {
                HiveOffer::Add(at) => {
                    let window = windows[at].window();
                    let (bits, process) = (window.bits(), window.process_id());
                    let add = MenuAction::AddToHive { hive: key, window: bits, process };
                    rows.push(action(add, &catalog.fill(ADD_TO, [name]), note_for(bits), false));
                }
                HiveOffer::TakeOut => {
                    let (bits, process) = (front.bits(), front.process_id());
                    let remove = MenuAction::RemoveFromHive { hive: key, window: bits, process };
                    rows.push(action(remove, &catalog.fill(REMOVE_FROM, [name]), None, false));
                    let named = MenuAction::NameInHive { hive: key, window: bits, process };
                    rows.push(action(named, &catalog.fill(NAME_IN, [name]), None, false));
                }
                HiveOffer::EditOnly => {}
            }
            if !matches!(offer, HiveOffer::Add(_)) {
                // The way to the hive's editor, right under its own rows.
                rows.push(action(MenuAction::EditHiveOf(key), &catalog.fill(EDIT_NAMED, [name]), None, false));
            }
        }
        rows
    }

    /// "Add to" `hive` on the window `bits`: bound to a member of its app
    /// whose rule takes it and that no window holds live, the guess's own
    /// member first; added as a new member only when no such member is free.
    pub(in crate::app::state) fn add_or_bind(&mut self, hive: &HiveRecord, bits: isize) {
        let bound = {
            let candidates = candidates_of(&self.windows.model, &self.windows.net);
            let Some(at) = candidates.iter().position(|candidate| candidate.window.bits() == bits) else {
                return;
            };
            let guess = self.hive_bound(hive, &candidates).into_iter().find(|(_, held)| *held == Some(at));
            let live = |member: &HiveMember| self.hives.bindings.is_live(&hive.id, member, &candidates);
            let free = free_members(&hive.members, &candidates[at].facts, &expanded_path, &live);
            let chosen = member_for_add(guess.as_ref().map(|(member, _)| member.as_str()), &free).map(str::to_owned);
            if let Some(member) = &chosen {
                self.hives.bindings.rebind(&hive.id, member, &candidates[at]);
            }
            chosen
        };
        let Some(member) = bound.and_then(|member| hive.members.iter().find(|known| known.id == member)) else {
            self.add_windows_to_hive(hive, &[bits]);
            return;
        };
        let title = self.windows.model.entry(bits).map(|entry| entry.reading.title.clone()).unwrap_or_default();
        let line = Phrase::new(BOUND)
            .with("window", title)
            .with("member", self.member_label_of(hive, member))
            .with_phrase("hive", hive_phrase(hive.name.as_deref()));
        self.note_hive_line(line, None);
    }

    /// "Name in" the hive with button `key`, for the window `window` of
    /// process `process`: its editor opens with the name field of the member
    /// the window is bound to live open.
    pub(in crate::app::state) fn name_in_hive(&mut self, bar: WindowHandle, (key, window, process): (u64, isize, u32)) {
        let Some(hive) = self.hive_of_key(key) else {
            return;
        };
        let member = {
            let candidates = candidates_of(&self.windows.model, &self.windows.net);
            let candidate = candidates.iter().find(|candidate| {
                candidate.window.bits() == window && candidate.window.process_id() == process
            });
            candidate.and_then(|candidate| self.hives.bindings.live_member(&hive.id, candidate)).map(str::to_owned)
        };
        let Some(member) = member else {
            return;
        };
        self.close_flyout(true);
        let request = RecordRequest { rename_member: Some(member), ..RecordRequest::of(RecordOpen::Hive(hive.id.clone())) };
        self.open_record_window(request, SettingsOpening::FromBar(bar));
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HiveOffer, free_members, hive_offer, member_for_add};
    use crate::app::windows::matcher::WindowFacts;
    use crate::config::{HiveMember, store_from_text};

    fn facts<'facts>(image_path: &'facts str, title: &'facts str, folder: Option<&'facts str>) -> WindowFacts<'facts> {
        WindowFacts {
            app_user_model_id: None,
            image_path,
            class: if folder.is_some() { "CabinetWClass" } else { "Window" },
            title,
            explorer_folder: folder,
            process_id: 1,
        }
    }

    #[test]
    fn only_a_member_whose_rule_takes_the_window_and_that_is_not_bound_live_is_free() {
        let store = store_from_text(
            "[hive.h]\n\
             [hive_member.h.dev]\norder = 1\nmatch_process = explorer.exe\nmatch_explorer_folder = F:\\Dev\n\
             [hive_member.h.old]\norder = 2\nmatch_process = code.exe\ntitle_rule = exactly\ntitle = hub.rs\n\
             [hive_member.h.one]\norder = 3\nmatch_process = wt.exe\ntitle_rule = any\n\
             [hive_member.h.two]\norder = 4\nmatch_process = wt.exe\ntitle_rule = any\n",
        );
        let members = &store.hives()[0].members;
        let same = |path: &str| path.to_owned();
        let none = |_: &HiveMember| false;
        let explorer = "C:\\Windows\\explorer.exe";
        let elsewhere = facts(explorer, "Users", Some("C:\\Users"));
        assert!(free_members(members, &elsewhere, &same, &none).is_empty(), "an Explorer member of another folder is never free");
        assert_eq!(free_members(members, &facts(explorer, "Dev", Some("F:\\Dev")), &same, &none), ["dev"]);
        let code = "C:\\Tools\\Code.exe";
        assert!(free_members(members, &facts(code, "notes.md", None), &same, &none).is_empty(), "a 1.0.0 exact-title member with another title is never free");
        assert_eq!(free_members(members, &facts(code, "hub.rs", None), &same, &none), ["old"]);
        let terminal = facts("C:\\Apps\\wt.exe", "pwsh", None);
        assert_eq!(free_members(members, &terminal, &same, &none), ["one", "two"]);
        let one_live = |member: &HiveMember| member.id == "one";
        assert_eq!(free_members(members, &terminal, &same, &one_live), ["two"], "a member bound live elsewhere is not free");
    }

    #[test]
    fn a_window_bound_live_is_taken_out_a_group_never_and_any_other_is_added() {
        assert_eq!(hive_offer(&[false]), HiveOffer::Add(0), "a guess or nothing: Add to");
        assert_eq!(hive_offer(&[true]), HiveOffer::TakeOut, "bound live: Remove from and Name in");
        assert_eq!(hive_offer(&[true, false, false]), HiveOffer::Add(1), "a group acts on its window not bound live");
        assert_eq!(hive_offer(&[true, true]), HiveOffer::EditOnly, "a group is never taken out");
    }

    #[test]
    fn add_to_binds_the_guess_s_free_member_first_and_writes_only_when_none_is_free() {
        assert_eq!(member_for_add(Some("two"), &["one", "two"]), Some("two"), "the guess's own member");
        assert_eq!(member_for_add(Some("busy"), &["one"]), Some("one"), "the guess's member is bound live elsewhere");
        assert_eq!(member_for_add(None, &["one", "two"]), Some("one"));
        assert_eq!(member_for_add(Some("one"), &[]), None, "every member of its app is bound live: a new one is written");
    }
}
