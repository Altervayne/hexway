//! What the routine and quick command editors are handed: every command and
//! routine with its keys as written and the line Start shows for it, and the
//! choices a step can take (the installed apps, the open windows, the hives,
//! Hexway's actions). Which record is open, which step is expanded and what
//! a new step or command is so far is the window's own state, `editor_view`'s,
//! carried across each new model.

// -- Crate Imports --
use crate::config::{EditorRecords, Module, RecordKeys, RoutineEntries};
use crate::locale::TextKey;

pub use super::editor_view::{DraftKind, EditorView, HiveListing};

/// A routine or quick command as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorItem {
    /// `routine.<id>` or `command.<id>`.
    pub section: String,
    pub name: String,
    /// What it does, as Start says it.
    pub line: String,
    /// It can run: a routine with a step this build cannot read cannot.
    pub usable: bool,
}

/// An installed app a step can open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppChoice {
    pub name: String,
    pub parsing_name: String,
}

/// A routine step whose stored app is listed under a new entry since an
/// update: the app it opens now. The step keeps what it stores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematchedStep {
    /// `routine_step.<routine>.<step>`.
    pub section: String,
    /// The app's AppsFolder name now.
    pub parsing_name: String,
}

/// A window open now, whose facts can fill a step's matcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowChoice {
    pub title: String,
    pub app_name: String,
    /// Its program's file name, as `match_process` takes it.
    pub process: String,
    pub app_user_model_id: Option<String>,
    pub explorer_folder: Option<String>,
    /// The window by its handle's bits, and its process, which a hive takes
    /// it by.
    pub window: isize,
    pub process_id: u32,
}

/// The run of a routine as its editor shows it: each step's station, the
/// step under way, and why it waits when a failure paused it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorRun {
    /// The routine, by section.
    pub routine: String,
    pub stations: Vec<crate::ui::StationState>,
    pub at: usize,
    pub paused: Option<String>,
    /// It is under way, not only showing how it ended.
    pub running: bool,
}

/// A hive a step can bring forward.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiveChoice {
    pub id: String,
    pub name: String,
}

/// A Hexway action a step or command can run, by its token and its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionChoice {
    pub token: &'static str,
    pub name: TextKey,
    /// The module it needs, while that is not added.
    pub not_added: Option<Module>,
}

/// Everything the editors show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorModel {
    pub records: EditorRecords,
    pub routines: Vec<EditorItem>,
    pub commands: Vec<EditorItem>,
    pub apps: Vec<AppChoice>,
    pub rematched: Vec<RematchedStep>,
    pub windows: Vec<WindowChoice>,
    pub hives: Vec<HiveChoice>,
    pub actions: Vec<ActionChoice>,
    /// Each connected screen's record id, in the settings' screen order, for
    /// a screen the file has a record of.
    pub screen_records: Vec<Option<String>>,
    /// The routine run under way, or the last one's end.
    pub run: Option<EditorRun>,
    pub view: EditorView,
}

impl EditorModel {
    /// Every item the list shows: the routines, then the commands.
    pub fn items(&self) -> impl Iterator<Item = &EditorItem> {
        self.routines.iter().chain(self.commands.iter())
    }

    /// The routine open in the editor.
    pub fn open_routine(&self) -> Option<&RoutineEntries> {
        let selected = self.view.selected.as_deref()?;
        self.records
            .routines
            .iter()
            .find(|routine| routine.keys.section == selected)
    }

    /// The command open in the editor.
    pub fn open_command(&self) -> Option<&RecordKeys> {
        let selected = self.view.selected.as_deref()?;
        self.records
            .commands
            .iter()
            .find(|command| command.section == selected)
    }

    /// The open routine's step at `index`, in run order.
    pub fn step(&self, index: usize) -> Option<&crate::config::StepEntries> {
        self.open_routine()?.steps.get(index)
    }

    /// The open routine's expanded step and its place.
    pub fn expanded_step(&self) -> Option<(usize, &crate::config::StepEntries)> {
        let expanded = self.view.expanded.as_deref()?;
        self.open_routine()?
            .steps
            .iter()
            .enumerate()
            .find(|(_, step)| step.keys.section == expanded)
    }

    /// The name the open record shows.
    pub fn open_name(&self) -> Option<&str> {
        let selected = self.view.selected.as_deref()?;
        self.items()
            .find(|item| item.section == selected)
            .map(|item| item.name.as_str())
    }

    /// The quick commands a routine can run: a search is left out, since a
    /// routine never runs one.
    pub fn runnable_commands(&self) -> Vec<&EditorItem> {
        let searches = |section: &str| {
            self.records.commands.iter().any(|command| {
                command.section == section
                    && command.value("kind").is_some_and(|kind| kind.eq_ignore_ascii_case("search"))
            })
        };
        self.commands.iter().filter(|command| !searches(&command.section)).collect()
    }

    /// The run of the routine open, while one is under way.
    pub fn open_run(&self) -> Option<&EditorRun> {
        let selected = self.view.selected.as_deref()?;
        self.run.as_ref().filter(|run| run.routine == selected)
    }

    /// Whether the apps list shows under the app field of `section`.
    pub fn chooses_app(&self, section: &str) -> bool {
        self.view.choosing_app.as_deref() == Some(section) && !self.view.filter.trim().is_empty()
    }

    /// Keep what the window had open, where it still exists.
    pub fn keep_view(&mut self, view: EditorView) {
        let exists = |section: &Option<String>| {
            section
                .as_deref()
                .is_some_and(|section| self.items().any(|item| item.section == section))
        };
        if !exists(&view.selected) && view.selected.is_some() {
            // The editor window keeps what it holds, to say it went.
            self.view = EditorView {
                window: view.window,
                made: view.made,
                pin_page: view.pin_page,
                to_side: view.to_side,
                for_terminal: view.for_terminal,
                ..EditorView::default()
            };
            return;
        }
        self.view = view;
        let steps: Vec<String> = self
            .open_routine()
            .map(|routine| {
                routine
                    .steps
                    .iter()
                    .map(|step| step.keys.section.clone())
                    .collect()
            })
            .unwrap_or_default();
        let held = |section: &Option<String>| {
            section
                .as_deref()
                .is_some_and(|section| steps.iter().any(|step| step == section))
        };
        if !held(&self.view.expanded) {
            self.view.expanded = None;
        }
        if !held(&self.view.capturing) {
            self.view.capturing = None;
        }
        if !held(&self.view.after_chips) {
            self.view.after_chips = None;
        }
        if !held(&self.view.insert_after) {
            self.view.insert_after = None;
        }
        let picking = self.view.choosing_app.clone();
        if !held(&picking) && picking != self.view.selected {
            self.view.choosing_app = None;
        }
    }
}
