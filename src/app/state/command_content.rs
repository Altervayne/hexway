//! What Start offers beside its tiles, built at each open: every quick command
//! and routine with one line saying what it does, the side panel's items in
//! the order the settings give, and what was opened lately. An entry that
//! names something gone, one this build cannot read, or a built-in action
//! that cannot be undone, is left off the panel: an item runs on one click.

// -- Crate Imports --
use super::AppState;
use super::routines::plan::{action_named, hive_step_name, label_of};
use crate::config::{BandEntry, Runnable, SettingKey, SideItem, StepRun, TileTarget, first_icon_row};
use crate::locale::{PluralKey, TemplateKey, TextKey};
use crate::ui::copy::{builtin_name, command_line, list_text, routine_name, seconds_text};
use crate::ui::{CommandContent, CommandKind, SideSlot, SideTarget, StartCommand};

const NO_STEPS: TextKey = TextKey::new("routine.line.no_steps");
const STEPS: PluralKey<1> = PluralKey::new("routine.line.steps", ["steps"]);
const WAIT: TemplateKey<1> = TemplateKey::new("routine.line.wait", ["time"]);

/// The built-in actions a side panel item can run, in the order "+ Add"
/// offers them: the person's places, then the tools.
pub(super) const SIDE_BUILTINS: [&str; 23] = [
    "this_pc",
    "file_explorer",
    "user_folder",
    "downloads",
    "documents",
    "pictures",
    "music",
    "videos",
    "recycle_bin",
    "lock",
    "show_desktop",
    "snip",
    "settings",
    "hexway_settings",
    "task_manager",
    "calculator",
    "clipboard_history",
    "emoji_panel",
    "run_dialog",
    "terminal",
    "terminal_admin",
    "control_panel",
    "hexway_config",
];

impl AppState {
    /// The quick commands, the routines, the side panel and the recent
    /// launches.
    pub(super) fn command_content(&self) -> CommandContent {
        let records = self.settings.session.store().start();
        let apps = &self.apps;
        let app_name = |name: &str| apps.app_name(name);
        let catalog = self.catalog();
        let mut commands: Vec<StartCommand> = records
            .commands()
            .iter()
            .map(|command| StartCommand {
                target: TileTarget::Command(command.id.clone()),
                name: command.name.clone(),
                line: command_line(&command.line, catalog),
                kind: kind_of(&command.run),
                steps: 0,
                usable: true,
                search: match &command.run {
                    Runnable::Search(query) => Some(query.clone()),
                    _ => None,
                },
            })
            .collect();
        for routine in records.routines() {
            let labels: Vec<String> = routine
                .steps
                .iter()
                .map(|step| match &step.run {
                    StepRun::Do(run) => label_of(run, &app_name).render(catalog),
                    StepRun::Command(id) => records
                        .commands()
                        .iter()
                        .find(|command| command.id == *id)
                        .map_or_else(|| id.clone(), |command| command.name.clone()),
                    StepRun::Wait(milliseconds) => {
                        catalog.fill(WAIT, [&seconds_text(*milliseconds, catalog)])
                    }
                    StepRun::Hive(id) => {
                        hive_step_name(self.settings.session.store().hives(), id).render(catalog)
                    }
                })
                .collect();
            let line = match routine.step_count {
                0 => catalog.text(NO_STEPS).to_owned(),
                count => catalog.count(STEPS, count, [&list_text(&labels, catalog)]),
            };
            commands.push(StartCommand {
                target: TileTarget::Routine(routine.id.clone()),
                name: routine_name(&routine.name, catalog),
                line,
                kind: CommandKind::Routine,
                steps: routine.step_count,
                usable: routine.usable,
                search: None,
            });
        }
        let effective = &self.settings.effective;
        let shown = |entry: &BandEntry| {
            let target = self.side_target(entry)?;
            match &target {
                SideTarget::Command(command) => commands.iter().any(|known| known.target == *command).then_some(target),
                SideTarget::Action { .. } => Some(target),
            }
        };
        let side = effective
            .start_side_items
            .iter()
            .filter_map(|item| match item {
                SideItem::Action(entry) => shown(entry).map(SideSlot::Action),
                SideItem::Icons(entries) => Some(SideSlot::Icons(entries.iter().filter_map(shown).collect())),
                SideItem::Divider => Some(SideSlot::Divider),
                SideItem::Unreadable(_) => None,
            })
            .collect();
        CommandContent {
            side,
            side_locked: effective.is_locked(SettingKey::StartSideItems),
            commands,
            recent: self.runs.history.recent(),
        }
    }

    /// What a side panel entry runs, or `None` for one Start leaves off: a
    /// built-in action that cannot be undone, or an entry it cannot read.
    pub(super) fn side_target(&self, entry: &BandEntry) -> Option<SideTarget> {
        match entry {
            BandEntry::Builtin(token) => {
                let action = action_named(token)?;
                let (label, destructive) = builtin_label(token)?;
                (!destructive).then(|| SideTarget::Action {
                    label: self.catalog().text(label).to_owned(),
                    action,
                })
            }
            BandEntry::Command(id) => Some(SideTarget::Command(TileTarget::Command(id.clone()))),
            BandEntry::Routine(id) => Some(SideTarget::Command(TileTarget::Routine(id.clone()))),
            BandEntry::Unreadable(_) => None,
        }
    }

    /// Every entry the side panel's first icon row could take that it does
    /// not hold: the built-in actions, then the quick commands and routines.
    pub(super) fn icon_row_candidates(&self) -> Vec<BandEntry> {
        let records = self.settings.session.store().start();
        let row = first_icon_row(&self.settings.effective.start_side_items);
        SIDE_BUILTINS
            .iter()
            .map(|token| BandEntry::Builtin((*token).to_owned()))
            .chain(
                records
                    .commands()
                    .iter()
                    .map(|command| BandEntry::Command(command.id.clone())),
            )
            .chain(
                records
                    .routines()
                    .iter()
                    .map(|routine| BandEntry::Routine(routine.id.clone())),
            )
            .filter(|entry| !row.contains(entry))
            .collect()
    }
}

/// What a quick command is, for its glyph.
fn kind_of(run: &Runnable) -> CommandKind {
    match run {
        Runnable::Open {
            target: TileTarget::Url(_),
            ..
        } => CommandKind::Link,
        Runnable::Open { .. } => CommandKind::Open,
        Runnable::Run { .. } => CommandKind::Run,
        Runnable::Action(token) => CommandKind::Action(action_named(token)),
        Runnable::Search(_) => CommandKind::Search,
    }
}

/// A built-in action's chip label, and whether it cannot be undone.
pub(super) fn builtin_label(token: &str) -> Option<(TextKey, bool)> {
    let destructive = matches!(token, "sign_out" | "restart" | "shut_down");
    builtin_name(token).map(|name| (name, destructive))
}
