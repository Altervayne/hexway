//! What a ring item is right now, read from what Hexway already holds: whether
//! it can run, is not known yet or is gone and why, and its name when it has
//! none of its own. An action whose module is not added is off, and names it.
//! Nothing here looks at the disk. An app is gone only once a
//! complete list of the apps says so, and a file only once a probe did.

// -- Crate Imports --
use crate::app::state::hive_words::SUGGESTED_NAME;
use crate::app::state::routines::plan::{action_named, label_of};
use crate::app::windows::app_lookup::AppLookup;
use crate::app::windows::bar_place::program_name;
use crate::app::windows::pin_identity::Shown;
use crate::config::{
    LauncherEntry, Module, ModuleSet, RingTarget, Runnable, SettingsStore, TileTarget, expand_environment_variables, launcher_named,
};
use crate::locale::{Catalog, TextKey};
use crate::platform::PathPresence;
use crate::ui::{ModuleLogo, SessionRows, action_logo};
use crate::ui::copy::{Phrase, builtin_name, not_added_reason, routine_name};

const NOT_INSTALLED: TextKey = TextKey::new("start.tile.not_installed");
const NOT_FOUND: TextKey = TextKey::new("start.tile.not_found");
const DRIVE_UNAVAILABLE: TextKey = TextKey::new("start.tile.drive_unavailable");
const TURNED_OFF: TextKey = TextKey::new("start.tile.turned_off");
const UNAVAILABLE: TextKey = TextKey::new("name.unavailable");

const QUICK_COMMAND: TextKey = TextKey::new("start.tile.line_command");
const ROUTINE: TextKey = TextKey::new("start.tile.line_routine");
const LAUNCHER: TextKey = TextKey::new("start.tile.line_launcher");
const APP: TextKey = TextKey::new("start.results.kind_app");
/// What a bare launcher with no label shows.
const FILES: TextKey = TextKey::new("name.seed_files");
const UNKNOWN_ITEM: TextKey = TextKey::new("ring.unknown_item");

/// Whether an item can run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ItemState {
    Ready,
    /// Nothing has said yet whether it is there: it shows and runs as ready.
    NotKnown,
    /// It runs nothing, for the reason given.
    Off(TextKey),
    /// It needs this module, which is not added.
    NotAdded(Module),
}

/// What Hexway holds about the things items open.
pub(super) struct Known<'a> {
    pub(super) store: &'a SettingsStore,
    pub(super) launchers: &'a [LauncherEntry],
    pub(super) lookup: &'a AppLookup,
    /// A complete list of the installed apps arrived.
    pub(super) apps_known: bool,
    /// What probes found of the items' paths.
    pub(super) probed: &'a [(String, PathPresence)],
    /// What a policy turns off.
    pub(super) sessions: SessionRows,
    /// The modules not added: an item that needs one shows, and runs nothing.
    pub(super) not_added: ModuleSet,
}

impl ItemState {
    /// Why it cannot run, in words; none for one that can, or may.
    pub(super) fn reason(self) -> Option<Phrase> {
        match self {
            ItemState::Off(why) => Some(Phrase::new(why)),
            ItemState::NotAdded(module) => Some(not_added_reason(module)),
            ItemState::Ready | ItemState::NotKnown => None,
        }
    }
}

impl Known<'_> {
    /// The logo an item opening `target` wears: that of the module whose
    /// action it starts, directly or through a saved command.
    pub(super) fn logo_of(&self, target: Option<&RingTarget>) -> Option<ModuleLogo> {
        let starts = match target {
            Some(RingTarget::Tile(TileTarget::Builtin(token))) => action_named(token),
            Some(RingTarget::Tile(TileTarget::Command(id))) => {
                let command = self.store.start().commands().iter().find(|command| command.id == *id);
                command.and_then(|command| match &command.run {
                    Runnable::Action(token) => action_named(token),
                    _ => None,
                })
            }
            _ => None,
        };
        starts.and_then(|action| action_logo(action, self.not_added))
    }

    /// Whether an item opening `target`, falling back to `target_path`, can
    /// run. No target is a kind this build does not know.
    pub(super) fn state_of(&self, target: Option<&RingTarget>, target_path: Option<&str>) -> ItemState {
        let start = self.store.start();
        let found = |found: bool| if found { ItemState::Ready } else { ItemState::Off(NOT_FOUND) };
        let tile = match target {
            None => return ItemState::Off(UNAVAILABLE),
            Some(RingTarget::Hive(id)) => return found(self.store.hives().iter().any(|hive| hive.id == *id)),
            Some(RingTarget::Tile(tile)) => tile,
        };
        match tile {
            TileTarget::App(name) => self.app_state(name, target_path),
            TileTarget::Path(path) => match self.presence(path) {
                None => ItemState::NotKnown,
                Some(PathPresence::Missing) => ItemState::Off(NOT_FOUND),
                Some(PathPresence::DriveUnavailable) => ItemState::Off(DRIVE_UNAVAILABLE),
                Some(PathPresence::Present | PathPresence::Folder | PathPresence::Unknown) => ItemState::Ready,
            },
            TileTarget::Url(_) => ItemState::Ready,
            TileTarget::Command(id) => match start.commands().iter().find(|command| command.id == *id).map(|command| &command.run) {
                Some(Runnable::Action(token)) => self.lacking(token).unwrap_or(ItemState::Ready),
                command => found(command.is_some()),
            },
            TileTarget::Routine(id) => match start.routines().iter().find(|routine| routine.id == *id) {
                Some(routine) if !routine.usable => ItemState::Off(UNAVAILABLE),
                routine => found(routine.is_some()),
            },
            TileTarget::Launcher(section) => found(launcher_named(self.launchers, section).is_some()),
            TileTarget::Builtin(token) => self.action_state(token),
        }
    }

    /// An app the list holds, or whose program is there or run by another
    /// listed app, is ready.
    fn app_state(&self, name: &str, program: Option<&str>) -> ItemState {
        if !self.apps_known {
            return ItemState::NotKnown;
        }
        if self.lookup.app_named(name).is_some() {
            return ItemState::Ready;
        }
        let Some(program) = program else {
            return ItemState::Off(NOT_INSTALLED);
        };
        if self.lookup.app_of_program(&expand_environment_variables(program)).is_some() {
            return ItemState::Ready;
        }
        match self.presence(program) {
            None => ItemState::NotKnown,
            Some(PathPresence::Missing | PathPresence::DriveUnavailable) => ItemState::Off(NOT_INSTALLED),
            Some(PathPresence::Present | PathPresence::Folder | PathPresence::Unknown) => ItemState::Ready,
        }
    }

    fn action_state(&self, token: &str) -> ItemState {
        let turned_off = match token {
            "lock" => self.sessions.lock.is_some(),
            "control_panel" => self.sessions.control_panel.is_some(),
            _ => false,
        };
        match action_named(token) {
            None => ItemState::Off(UNAVAILABLE),
            Some(_) if turned_off => ItemState::Off(TURNED_OFF),
            Some(_) => self.lacking(token).unwrap_or(ItemState::Ready),
        }
    }

    /// The state of the action `token` while the module it needs is not added.
    fn lacking(&self, token: &str) -> Option<ItemState> {
        action_named(token)?.needs().lacks(self.not_added).map(ItemState::NotAdded)
    }

    fn presence(&self, path: &str) -> Option<PathPresence> {
        self.probed.iter().find(|(probed, _)| probed == path).map(|(_, presence)| *presence)
    }

    /// The name of what an item opens, a file's read off its path. A thing
    /// that is gone, or an app nothing names yet, is named by its kind.
    pub(super) fn name_of(&self, target: Option<&RingTarget>, catalog: &Catalog) -> String {
        let start = self.store.start();
        let text = |key: TextKey| catalog.text(key).to_owned();
        let tile = match target {
            None => return text(UNKNOWN_ITEM),
            Some(RingTarget::Hive(id)) => {
                let hive = self.store.hives().iter().find(|hive| hive.id == *id);
                let unnamed = catalog.text(SUGGESTED_NAME);
                return hive.map_or(unnamed, |hive| hive.name_or(unnamed)).to_owned();
            }
            Some(RingTarget::Tile(tile)) => tile,
        };
        match tile {
            TileTarget::Builtin(token) => builtin_name(token).map_or_else(|| text(UNKNOWN_ITEM), text),
            TileTarget::Command(id) => {
                let command = start.commands().iter().find(|command| command.id == *id);
                command.map_or_else(|| text(QUICK_COMMAND), |command| command.name.clone())
            }
            TileTarget::Routine(id) => {
                let routine = start.routines().iter().find(|routine| routine.id == *id);
                routine.map_or_else(|| text(ROUTINE), |routine| routine_name(&routine.name, catalog))
            }
            TileTarget::Launcher(section) => match launcher_named(self.launchers, section) {
                Some(launcher) if launcher.label.is_empty() => text(FILES),
                Some(launcher) => launcher.label.clone(),
                None => text(LAUNCHER),
            },
            TileTarget::Url(_) => {
                let opens = Runnable::Open { target: tile.clone(), arguments: Vec::new() };
                label_of(&opens, &|_| None).render(catalog)
            }
            TileTarget::App(_) => text(APP),
            TileTarget::Path(path) => last_part(path),
        }
    }
}

/// The name of an app with no label that shows as `shown`, when neither a list
/// nor its program names it: its program's file while it shows as that, else
/// its kind. Its stored name is an identifier and never shows.
pub(super) fn unnamed_app(shown: &Shown<'_>, catalog: &Catalog) -> String {
    match shown {
        Shown::Program(path) => program_name(path),
        Shown::App(_) | Shown::Rematched(_) | Shown::AsStored => catalog.text(APP).to_owned(),
    }
}

/// The last part of a path.
fn last_part(text: &str) -> String {
    text.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(text).to_owned()
}

/// The files whose presence decides whether an item can run, each once.
pub(super) fn paths_to_probe<'a>(targets: impl Iterator<Item = (Option<&'a RingTarget>, Option<&'a str>)>) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for (target, target_path) in targets {
        let path = match target {
            Some(RingTarget::Tile(TileTarget::Path(path))) => Some(path.as_str()),
            Some(RingTarget::Tile(TileTarget::App(_))) => target_path,
            _ => None,
        };
        if let Some(path) = path.filter(|path| !paths.iter().any(|held| held == path)) {
            paths.push(path.to_owned());
        }
    }
    paths
}
