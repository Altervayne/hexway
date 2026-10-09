//! What Start offers beside its tiles, built at each open: every quick command
//! and routine with one line saying what it does, the band's chips in the
//! order the settings give, and what was opened lately. A band entry that
//! names something gone, or a built-in action that cannot be undone, is left
//! off the band: a chip runs on one click.

// -- Crate Imports --
use super::AppState;
use super::routine_plan::{action_named, hive_step_name, label_of, seconds_text};
use crate::config::{BandEntry, Runnable, StepRun, TileTarget};
use crate::ui::{BandItem, CommandContent, CommandKind, StartCommand};

impl AppState {
    /// The quick commands, the routines, the band and the recent launches.
    pub(super) fn command_content(&self) -> CommandContent {
        let records = self.settings.session.store().start();
        let apps = &self.apps;
        let app_name = |name: &str| apps.app_name(name);
        let mut commands: Vec<StartCommand> = records
            .commands()
            .iter()
            .map(|command| StartCommand {
                target: TileTarget::Command(command.id.clone()),
                name: command.name.clone(),
                line: command.description.clone(),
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
                    StepRun::Do(run) => label_of(run, &app_name),
                    StepRun::Command(id) => records
                        .commands()
                        .iter()
                        .find(|command| command.id == *id)
                        .map_or_else(|| id.clone(), |command| command.name.clone()),
                    StepRun::Wait(milliseconds) => {
                        format!("wait {}", seconds_text(*milliseconds))
                    }
                    StepRun::Hive(id) => hive_step_name(self.settings.session.store().hives(), id),
                })
                .collect();
            let line = match routine.step_count {
                0 => "No steps".to_owned(),
                1 => format!("1 step: {}", labels.join(", ")),
                count => format!("{count} steps: {}", labels.join(", ")),
            };
            commands.push(StartCommand {
                target: TileTarget::Routine(routine.id.clone()),
                name: routine.name.clone(),
                line,
                kind: CommandKind::Routine,
                steps: routine.step_count,
                usable: routine.usable,
                search: None,
            });
        }
        let band = self
            .settings
            .effective
            .start_band
            .iter()
            .filter_map(|entry| match entry {
                BandEntry::Builtin(token) => {
                    let action = action_named(token)?;
                    let (label, destructive) = builtin_label(token);
                    (!destructive).then(|| BandItem::Action {
                        label: label.to_owned(),
                        action,
                    })
                }
                BandEntry::Command(id) => Some(BandItem::Command(TileTarget::Command(id.clone()))),
                BandEntry::Routine(id) => Some(BandItem::Command(TileTarget::Routine(id.clone()))),
                BandEntry::Unreadable(_) => None,
            })
            .collect();
        CommandContent {
            band,
            commands,
            recent: self.runs.history.recent(),
        }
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
pub(super) fn builtin_label(token: &str) -> (&'static str, bool) {
    match token {
        "lock" => ("Lock", false),
        "show_desktop" => ("Show desktop", false),
        "snip" => ("Snip", false),
        "settings" => ("Settings", false),
        "hexway_config" => ("config.ini", false),
        "hexway_settings" => ("Hexway settings", false),
        "sign_out" => ("Sign out", true),
        "restart" => ("Restart", true),
        _ => ("Shut down", true),
    }
}
