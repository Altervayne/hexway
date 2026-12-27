//! What the routine and quick command editors are handed with each settings
//! model: every command and routine with its keys as written and the line
//! Start shows for it, and what a step can pick from: the installed apps,
//! the windows open now, the hives, and Hexway's actions.

// -- Crate Imports --
use super::super::AppState;
use super::super::routines::plan::action_named;
use super::side_builtins::SIDE_BUILTINS;
use crate::app::routine::rematched_targets;
use crate::config::{TileTarget, editor_records};
use crate::ui::copy::builtin_name;
use crate::ui::{
    ActionChoice, AppChoice, CommandKind, EditorItem, EditorModel, HiveChoice, RematchedStep,
    WindowChoice,
};

/// The actions a step can run beyond the side panel's: these ask first.
const ASKING_ACTIONS: [&str; 3] = ["sign_out", "restart", "shut_down"];

impl AppState {
    /// The editors' part of the settings model.
    pub(in crate::app::state) fn editor_model(&self) -> EditorModel {
        let store = self.settings.session.store();
        let content = self.command_content();
        let item = |target: &TileTarget, name: &str, line: &str, usable: bool| EditorItem {
            section: target.to_text(),
            name: name.to_owned(),
            line: line.to_owned(),
            usable,
        };
        let (routines, commands): (Vec<_>, Vec<_>) = content
            .commands
            .iter()
            .partition(|command| command.kind == CommandKind::Routine);
        let apps = self
            .apps
            .list()
            .iter()
            .map(|app| AppChoice {
                name: app.display_name.clone(),
                parsing_name: app.parsing_name.clone(),
            })
            .collect();
        let windows = self
            .windows
            .model
            .entries()
            .iter()
            .filter(|entry| entry.is_listed())
            .map(|entry| {
                let identity = entry.identity.as_ref();
                let aumid = identity.and_then(|identity| identity.app_user_model_id.clone());
                let image = identity
                    .and_then(|identity| identity.hosted_image_path.clone())
                    .unwrap_or_else(|| entry.process.image_path.clone());
                let process = image
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let stem = process
                    .rsplit_once('.')
                    .map_or(process.as_str(), |(stem, _)| stem);
                let app_name = aumid
                    .as_deref()
                    .and_then(|aumid| self.apps.app_name(aumid))
                    .unwrap_or_else(|| stem.to_owned());
                WindowChoice {
                    title: entry.reading.title.clone(),
                    app_name,
                    process,
                    app_user_model_id: aumid,
                    explorer_folder: identity.and_then(|identity| identity.explorer_folder.clone()),
                    window: entry.bits(),
                    process_id: entry.window().process_id(),
                }
            })
            .collect();
        let unnamed = self
            .catalog()
            .text(super::super::hive_words::SUGGESTED_NAME);
        let hives = store
            .hives()
            .iter()
            .map(|hive| HiveChoice {
                id: hive.id.clone(),
                name: hive.name_or(unnamed).to_owned(),
            })
            .collect();
        let not_added = self.modules.others();
        let actions = SIDE_BUILTINS
            .iter()
            .chain(ASKING_ACTIONS.iter())
            .filter_map(|token| {
                Some(ActionChoice {
                    token,
                    name: builtin_name(token)?,
                    not_added: action_named(token).and_then(|action| action.needs().lacks(not_added)),
                })
            })
            .collect();
        EditorModel {
            records: editor_records(store),
            routines: routines
                .into_iter()
                .map(|command| {
                    item(
                        &command.target,
                        &command.name,
                        &command.line,
                        command.usable,
                    )
                })
                .collect(),
            commands: commands
                .into_iter()
                .map(|command| {
                    item(
                        &command.target,
                        &command.name,
                        &command.line,
                        command.usable,
                    )
                })
                .collect(),
            apps,
            rematched: self.rematched_steps(),
            windows,
            hives,
            actions,
            screen_records: self
                .settings
                .screens
                .iter()
                .map(|screen| screen.record.clone())
                .collect(),
            run: self.runs.runner.editor_run(self.catalog()),
            view: Default::default(),
        }
    }

    /// The routine steps whose stored app is listed under a new entry now,
    /// resolved as a run resolves them: a hive's rebuild routine as that
    /// hive's rebuild does.
    fn rematched_steps(&self) -> Vec<RematchedStep> {
        let store = self.settings.session.store();
        let steps = store.start().routines().iter().flat_map(|routine| {
            let rebuilt = store.hives().iter().find(|hive| hive.rebuild.as_deref() == Some(routine.id.as_str()));
            rematched_targets(routine, rebuilt, &self.windows.lookup, self.apps.is_known())
                .into_iter()
                .map(|(step, parsing_name)| RematchedStep {
                    section: format!("routine_step.{}.{step}", routine.id),
                    parsing_name,
                })
        });
        steps.collect()
    }
}
