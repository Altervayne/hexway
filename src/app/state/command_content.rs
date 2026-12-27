//! What Start offers beside its tiles, built at each open: every quick command
//! and routine with one line saying what it does, the side panel's items in
//! the order the settings give and what they run, the places and tools its
//! "+ Add" offers, what was opened lately, and the `config.ini` launchers,
//! whose targets the menus of their tiles read. An entry that names something
//! gone, one this build cannot read, or a built-in action that cannot be
//! undone, is left off the panel: an item runs on one click.

// -- Crate Imports --
use super::AppState;
use super::routines::plan::{action_named, hive_step_name, label_of};
use super::setup::{SIDE_PLACES, SIDE_TOOLS};
use crate::config::{BandEntry, Runnable, SettingKey, SideItem, StepRun, TileTarget, ends_session};
use crate::locale::{PluralKey, TemplateKey, TextKey};
use crate::ui::copy::{builtin_name, command_line, describe_run, list_text, routine_name, seconds_text};
use crate::ui::{CommandContent, CommandKind, SideList, SideOffer, SideSlot, SideTarget, StartCommand};

const NO_STEPS: TextKey = TextKey::new("routine.line.no_steps");
const STEPS: PluralKey<1> = PluralKey::new("routine.line.steps", ["steps"]);
const WAIT: TemplateKey<1> = TemplateKey::new("routine.line.wait", ["time"]);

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
                // An app is said by the name All apps lists it by.
                line: match kind_of(&command.run) {
                    CommandKind::App => describe_run(&command.run, catalog, &app_name),
                    _ => command_line(&command.line, catalog),
                },
                kind: kind_of(&command.run),
                steps: 0,
                usable: true,
                search: match &command.run {
                    Runnable::Search(query) => Some(query.clone()),
                    _ => None,
                },
                path: match &command.run {
                    Runnable::Open { target: TileTarget::Path(path), .. } => Some(path.clone()),
                    _ => None,
                },
                app: match &command.run {
                    Runnable::Open { target: TileTarget::App(name), .. } => Some(name.clone()),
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
                path: None,
                app: None,
            });
        }
        let effective = &self.settings.effective;
        let shown = |entry: &BandEntry| self.side_target(entry).filter(|_| self.side_entry_shown(entry));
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
            side_offers: self.side_offers(),
            side_held: self.side_held(),
            side_locked: effective.is_locked(SettingKey::StartSideItems),
            side_fixed: effective.is_locked(SettingKey::StartSide),
            commands,
            recent: self.runs.history.recent(),
            folders: super::start_input::probed_folders(&self.start.probed),
            launchers: effective.launcher.entries.clone(),
            not_added: self.modules.others(),
        }
    }

    /// What the side panel's entries run, as a tile names it: a quick
    /// command that only opens something also as what it opens.
    fn side_held(&self) -> Vec<TileTarget> {
        let records = self.settings.session.store().start();
        let entries = self.settings.effective.start_side_items.iter().flat_map(|item| item.entries().iter());
        let mut held = Vec::new();
        for entry in entries {
            match entry {
                BandEntry::Builtin(token) => held.push(TileTarget::Builtin(token.clone())),
                BandEntry::Routine(id) => held.push(TileTarget::Routine(id.clone())),
                BandEntry::Command(id) => {
                    held.push(TileTarget::Command(id.clone()));
                    let command = records.commands().iter().find(|command| command.id == *id);
                    if let Some(Runnable::Open { target, arguments }) = command.map(|command| &command.run) {
                        held.extend(arguments.is_empty().then(|| target.clone()));
                    }
                }
                BandEntry::Unreadable(_) => {}
            }
        }
        held
    }

    /// Whether Start shows a side panel entry: a built-in action it can
    /// undo, or a quick command or routine the settings hold.
    pub(super) fn side_entry_shown(&self, entry: &BandEntry) -> bool {
        let records = self.settings.session.store().start();
        match entry {
            BandEntry::Command(id) => records.commands().iter().any(|command| command.id == *id),
            BandEntry::Routine(id) => records.routines().iter().any(|routine| routine.id == *id),
            _ => self.side_target(entry).is_some(),
        }
    }

    /// The places and tools "+ Add" offers the side panel, less those it
    /// holds already and those whose module is not added.
    fn side_offers(&self) -> Vec<SideOffer> {
        let held = &self.settings.effective.start_side_items;
        let lists = [(SideList::Places, &SIDE_PLACES[..]), (SideList::Tools, &SIDE_TOOLS[..])];
        lists
            .into_iter()
            .flat_map(|(list, tokens)| tokens.iter().map(move |token| (list, BandEntry::Builtin((*token).to_owned()))))
            .filter(|(_, entry)| self.is_offered(entry) && !held.iter().any(|item| item.entries().contains(entry)))
            .filter_map(|(list, entry)| Some(SideOffer { target: self.side_target(&entry)?, entry, list }))
            .collect()
    }

    /// Whether "+ Add" offers `entry`: not an action whose module is not
    /// added. One the panel holds already stays.
    pub(super) fn is_offered(&self, entry: &BandEntry) -> bool {
        match entry {
            BandEntry::Builtin(token) => action_named(token).is_none_or(|action| action.needs().met(self.modules.others())),
            _ => true,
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
}

/// What a quick command is, for its glyph.
fn kind_of(run: &Runnable) -> CommandKind {
    match run {
        Runnable::Open {
            target: TileTarget::Url(_),
            ..
        } => CommandKind::Link,
        Runnable::Open {
            target: TileTarget::App(_),
            ..
        } => CommandKind::App,
        Runnable::Open { .. } => CommandKind::Open,
        Runnable::Run { .. } => CommandKind::Run,
        Runnable::Action(token) => CommandKind::Action(action_named(token)),
        Runnable::Search(_) => CommandKind::Search,
    }
}

/// A built-in action's chip label, and whether it cannot be undone.
pub(super) fn builtin_label(token: &str) -> Option<(TextKey, bool)> {
    let destructive = ends_session(token);
    builtin_name(token).map(|name| (name, destructive))
}
