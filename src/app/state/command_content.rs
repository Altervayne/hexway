//! What Start offers beside its tiles, built at each open: every quick command
//! and routine with one line saying what it does, the band's chips in the
//! order the settings give, and what was opened lately. A band entry that
//! names something gone, or a built-in action that cannot be undone, is left
//! off the band: a chip runs on one click.

// -- Crate Imports --
use super::AppState;
use super::routines::plan::{action_named, hive_step_name, label_of};
use crate::config::{BandEntry, Runnable, SettingKey, StepRun, TileTarget};
use crate::locale::{PluralKey, TemplateKey, TextKey};
use crate::ui::copy::{builtin_name, command_line, list_text, routine_name, seconds_text};
use crate::ui::{BandItem, BandOffer, BandSlot, CommandContent, CommandKind, StartCommand};

const NO_STEPS: TextKey = TextKey::new("routine.line.no_steps");
const STEPS: PluralKey<1> = PluralKey::new("routine.line.steps", ["steps"]);
const WAIT: TemplateKey<1> = TemplateKey::new("routine.line.wait", ["time"]);

/// The built-in actions a Quickbar chip can run, in the order "+ Add" offers
/// them.
pub(super) const BAND_BUILTINS: [&str; 16] = [
    "lock",
    "show_desktop",
    "snip",
    "settings",
    "hexway_settings",
    "task_manager",
    "file_explorer",
    "calculator",
    "clipboard_history",
    "emoji_panel",
    "recycle_bin",
    "run_dialog",
    "terminal",
    "terminal_admin",
    "control_panel",
    "hexway_config",
];

impl AppState {
    /// The quick commands, the routines, the band and the recent launches.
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
        let band = effective
            .start_band
            .iter()
            .enumerate()
            .filter_map(|(entry, written)| {
                let item = self.band_item(written)?;
                Some(BandSlot { entry, item })
            })
            .collect();
        CommandContent {
            band,
            band_offers: self.band_offers(),
            band_locked: effective.is_locked(SettingKey::StartBand),
            commands,
            recent: self.runs.history.recent(),
        }
    }

    /// What a Quickbar entry runs, or `None` for one Start leaves off: a
    /// built-in action that cannot be undone, or an entry it cannot read.
    fn band_item(&self, entry: &BandEntry) -> Option<BandItem> {
        match entry {
            BandEntry::Builtin(token) => {
                let action = action_named(token)?;
                let (label, destructive) = builtin_label(token)?;
                (!destructive).then(|| BandItem::Action {
                    label: self.catalog().text(label).to_owned(),
                    action,
                })
            }
            BandEntry::Command(id) => Some(BandItem::Command(TileTarget::Command(id.clone()))),
            BandEntry::Routine(id) => Some(BandItem::Command(TileTarget::Routine(id.clone()))),
            BandEntry::Unreadable(_) => None,
        }
    }

    /// Every entry the Quickbar could take that it does not hold: the
    /// built-in actions, then the quick commands and routines.
    pub(super) fn band_candidates(&self) -> Vec<BandEntry> {
        let records = self.settings.session.store().start();
        BAND_BUILTINS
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
            .filter(|entry| !self.settings.effective.start_band.contains(entry))
            .collect()
    }

    fn band_offers(&self) -> Vec<BandOffer> {
        self.band_candidates()
            .into_iter()
            .filter_map(|entry| {
                let item = self.band_item(&entry)?;
                Some(BandOffer { entry, item })
            })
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
