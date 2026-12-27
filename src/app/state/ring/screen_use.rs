//! Which runs take a picture of the screen or show a tool over it, so that
//! the ring is off the screen before they start: Hexway's own tools, whether
//! as an action or as their programs, and Windows' Snipping Tool, picked on
//! their own or through a quick command or a routine.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::run::RingRun;
use crate::app::state::apps_list::module_apps::module_of;
use crate::app::state::routines::plan::action_named;
use crate::app::windows::app_lookup::AppLookup;
use crate::config::{LauncherEntry, ModuleSet, Runnable, StartRecords, StepRun, TileTarget, launcher_named};
use crate::ui::{QuickAction, StartRun};

/// Windows' Snipping Tool: its package, its program, and the links it opens.
const SNIPPING_PACKAGE: &str = "microsoft.screensketch_";
const SNIPPING_PROGRAM: &str = "snippingtool.exe";
const SNIPPING_LINKS: [&str; 2] = ["ms-screenclip:", "ms-screensketch:"];

/// What tells a screen tool from any other thing a run opens.
pub(super) struct ScreenTools<'a> {
    pub(super) records: &'a StartRecords,
    pub(super) launchers: &'a [LauncherEntry],
    pub(super) lookup: &'a AppLookup,
    /// The folder Hexway and its modules' programs are in.
    pub(super) own_folder: Option<&'a Path>,
    /// The modules not added: their actions open nothing over the screen.
    pub(super) not_added: ModuleSet,
}

impl ScreenTools<'_> {
    /// Whether `run` starts a screen tool, now or in one of its steps.
    pub(super) fn starts_one(&self, run: &RingRun) -> bool {
        match run {
            RingRun::Start(StartRun::Quick(action)) => self.action_is_one(*action),
            RingRun::Start(StartRun::Command { target, .. } | StartRun::Open { target, .. }) => self.target_is_one(target),
            RingRun::Record(target) => self.target_is_one(target),
            RingRun::Start(_) | RingRun::Search(_) | RingRun::Hive(_) => false,
        }
    }

    fn target_is_one(&self, target: &TileTarget) -> bool {
        match target {
            TileTarget::App(name) => {
                let program = self.lookup.app_named(name).and_then(|app| app.link_target.as_deref());
                name.to_lowercase().starts_with(SNIPPING_PACKAGE) || program.is_some_and(|program| self.program_is_one(program))
            }
            TileTarget::Path(text) | TileTarget::Url(text) => self.program_is_one(text),
            TileTarget::Launcher(section) => {
                launcher_named(self.launchers, section).is_some_and(|launcher| self.program_is_one(&launcher.target))
            }
            TileTarget::Builtin(token) => action_named(token).is_some_and(|action| self.action_is_one(action)),
            TileTarget::Command(id) => {
                let command = self.records.commands().iter().find(|command| command.id == *id);
                command.is_some_and(|command| self.runnable_is_one(&command.run))
            }
            TileTarget::Routine(id) => {
                let routine = self.records.routines().iter().find(|routine| routine.id == *id);
                routine.is_some_and(|routine| {
                    routine.steps.iter().any(|step| match &step.run {
                        StepRun::Do(run) => self.runnable_is_one(run),
                        StepRun::Command(id) => self.target_is_one(&TileTarget::Command(id.clone())),
                        StepRun::Wait(_) | StepRun::Hive(_) => false,
                    })
                })
            }
        }
    }

    fn runnable_is_one(&self, run: &Runnable) -> bool {
        match run {
            Runnable::Open { target, .. } => self.target_is_one(target),
            Runnable::Run { program, .. } => self.program_is_one(program),
            Runnable::Action(token) => action_named(token).is_some_and(|action| self.action_is_one(action)),
            Runnable::Search(_) => false,
        }
    }

    fn action_is_one(&self, action: QuickAction) -> bool {
        action_uses_screen(action) && action.needs().met(self.not_added)
    }

    /// Whether the program or link `text` is a screen tool's.
    fn program_is_one(&self, text: &str) -> bool {
        let lower = text.trim().to_lowercase();
        SNIPPING_LINKS.iter().any(|link| lower.starts_with(link))
            || lower.rsplit(['\\', '/']).next() == Some(SNIPPING_PROGRAM)
            || self.own_folder.is_some_and(|folder| module_of(text, folder).is_some())
    }
}

/// Every action is named here, so a new one is never left out unseen.
fn action_uses_screen(action: QuickAction) -> bool {
    match action {
        QuickAction::Snip
        | QuickAction::SnipRegion
        | QuickAction::SnipWindow
        | QuickAction::SnipScreen
        | QuickAction::SnipAllScreens
        | QuickAction::SnipText
        | QuickAction::SnipVideo
        | QuickAction::Measure
        | QuickAction::PickColour => true,
        QuickAction::Lock
        | QuickAction::OpenSettings
        | QuickAction::OpenHexwayConfig
        | QuickAction::OpenHexwaySettings
        | QuickAction::ShowDesktop
        | QuickAction::Converter
        | QuickAction::ColourHistory
        | QuickAction::ModuleHistory
        | QuickAction::SignOut
        | QuickAction::Restart
        | QuickAction::ShutDown
        | QuickAction::TaskManager
        | QuickAction::FileExplorer
        | QuickAction::Calculator
        | QuickAction::ClipboardHistory
        | QuickAction::PauseClipboard
        | QuickAction::ResumeClipboard
        | QuickAction::EmojiPanel
        | QuickAction::RecycleBin
        | QuickAction::RunDialog
        | QuickAction::TrayIcons
        | QuickAction::TrayIcon(_)
        | QuickAction::QuietMode
        | QuickAction::FocusSession
        | QuickAction::ReplaceTaskbar
        | QuickAction::BringBackTaskbar
        | QuickAction::SwitchUser
        | QuickAction::Sleep
        | QuickAction::Hibernate
        | QuickAction::AccountSettings
        | QuickAction::Terminal
        | QuickAction::TerminalAdmin
        | QuickAction::ControlPanel
        | QuickAction::PersonalFolder
        | QuickAction::Downloads
        | QuickAction::Documents
        | QuickAction::Pictures
        | QuickAction::Music
        | QuickAction::Videos
        | QuickAction::ThisPc => false,
    }
}
