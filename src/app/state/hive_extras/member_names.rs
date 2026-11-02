//! What a hive's members are called, and the name the person gives one. A
//! member shows the name it was given; without one, its window's title
//! while it is open, else its label (`member_label`): its app's name,
//! numbered among the hive's unnamed copies of that app. A name is given in
//! the hive's editor, reached from the window's menu too, and is one step of
//! the bar's history. A closed member its hive's rebuild routine has no step
//! for is said so on a switch's line and in the editor.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_words::{A_WINDOW, HISTORY_RENAME_MEMBER, MEMBER_NUMBERED, NO_STEP, SAVED, hive_phrase};
use crate::app::hives::binding::Candidate;
use crate::app::hives::member_app::member_shown;
use crate::app::hives::member_label::{LabelWords, member_label};
use crate::app::windows::pin_identity::{Shown, shown_icon};
use crate::config::{AppIconTarget, HiveMember, HiveRecord, app_icon_for, set_member_name};
use crate::platform::InstalledApp;
use crate::ui::IconOf;
use crate::ui::copy::{Phrase, routine_name};

impl AppState {
    /// What `member`'s stored app shows as now.
    pub(in crate::app::state) fn member_shown_of(&self, member: &HiveMember) -> Shown<'_> {
        member_shown(member, &self.windows.lookup, self.apps.is_known())
    }

    /// The installed app `member` shows as and opens: its stored app while
    /// listed, else the one now listed for its program.
    pub(in crate::app::state) fn member_app_of(&self, member: &HiveMember) -> Option<&InstalledApp> {
        match self.member_shown_of(member) {
            Shown::App(app) | Shown::Rematched(app) => Some(app),
            Shown::Program(_) | Shown::AsStored => None,
        }
    }

    /// The icon `member` shows while closed: its app's, or the one the person
    /// chose for its stored app; none when no listed app stands for it.
    pub(in crate::app::state) fn member_icon_of(&self, member: &HiveMember) -> Option<IconOf> {
        let stored = member.app.as_deref()?;
        let shown = self.member_shown_of(member);
        if matches!(shown, Shown::AsStored) {
            return None;
        }
        let icons = self.settings.session.store().start().app_icons();
        let chosen = app_icon_for(icons, &AppIconTarget::App(stored.to_owned())).is_some();
        Some(shown_icon(IconOf::App(stored.to_owned()), &shown, chosen))
    }

    /// The label of `member` of `hive`: never its id.
    pub(in crate::app::state) fn member_label_of(&self, hive: &HiveRecord, member: &HiveMember) -> String {
        let catalog = self.catalog();
        let app_name = |member: &HiveMember| self.member_app_of(member).map(|app| app.display_name.clone());
        let numbered = |app: &str, number: usize| {
            Phrase::new(MEMBER_NUMBERED).with("app", app).with("number", number.to_string()).render(catalog)
        };
        let words = LabelWords { app_name: &app_name, numbered: &numbered, generic: catalog.text(A_WINDOW) };
        member_label(&hive.members, member, &words)
    }

    /// What `member` of `hive` would be called with no name: its field's
    /// placeholder.
    pub(in crate::app::state) fn unnamed_label_of(&self, hive: &HiveRecord, member: &HiveMember) -> String {
        let mut unnamed = hive.clone();
        unnamed.members.iter_mut().filter(|known| known.id == member.id).for_each(|known| known.name = None);
        let mut member = member.clone();
        member.name = None;
        self.member_label_of(&unnamed, &member)
    }

    /// Whether `hive` reopens its closed members with a routine that has no
    /// step for `member`.
    pub(in crate::app::state) fn no_rebuild_step(&self, hive: &HiveRecord, member: &HiveMember) -> bool {
        let Some(routine) = hive.rebuild.as_deref().filter(|_| hive.reopens()) else {
            return false;
        };
        let reference = format!("hive_member.{}.{}", hive.id, member.id);
        let store = self.settings.session.store();
        let Some(record) = store.start().routines().iter().find(|record| record.id == routine) else {
            return false;
        };
        !record.steps.iter().any(|step| step.member.as_deref().is_some_and(|named| named.eq_ignore_ascii_case(&reference)))
    }

    /// What a switch's line says of `hive`'s members that stayed closed
    /// (none of `open`, by member id) and that its rebuild routine has no
    /// step for.
    pub(in crate::app::state) fn no_step_notes(&self, hive: &HiveRecord, open: &[String]) -> Vec<Phrase> {
        let store = self.settings.session.store();
        let routine = hive.rebuild.as_deref().and_then(|id| store.start().routines().iter().find(|record| record.id == id));
        let Some(routine) = routine else {
            return Vec::new();
        };
        let name = routine_name(&routine.name, self.catalog());
        hive.members
            .iter()
            .filter(|member| member.is_usable() && !open.contains(&member.id) && self.no_rebuild_step(hive, member))
            .map(|member| Phrase::new(NO_STEP).with("routine", name.clone()).with("member", self.member_label_of(hive, member)))
            .collect()
    }

    /// What `member` of `hive` shows: its given name, else the title of the
    /// window it is (`open`), else its label.
    pub(in crate::app::state) fn member_title(
        &self,
        hive: &HiveRecord,
        member: &HiveMember,
        open: Option<&Candidate<'_>>,
    ) -> String {
        match (&member.name, open) {
            (Some(name), _) => name.clone(),
            (None, Some(open)) if !open.facts.title.trim().is_empty() => open.facts.title.to_owned(),
            _ => self.member_label_of(hive, member),
        }
    }

    /// Give `member` of `hive` the name `name`, or take its name away when
    /// `name` is empty or spaces only: one step of the bar's history.
    pub(in crate::app::state) fn rename_member(&mut self, hive: &HiveRecord, member: &str, name: &str) {
        let known = hive.members.iter().find(|known| known.id == member);
        if known.is_none_or(|known| known.name.as_deref().unwrap_or("") == name.trim()) {
            return;
        }
        let operations = set_member_name(hive, member, name);
        let line = Phrase::new(SAVED).with_phrase("hive", hive_phrase(hive.name.as_deref()));
        self.commit_hive_edit(HISTORY_RENAME_MEMBER, &operations, line);
    }
}
