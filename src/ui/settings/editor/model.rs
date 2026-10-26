//! What the routine and quick command editors are handed: every command and
//! routine with its keys as written and the line Start shows for it, and the
//! choices a step can take (the installed apps, the open windows, the hives,
//! Hexway's actions). Which record is open, which step is expanded and what
//! a new step or command is so far is the window's own state, kept here so
//! every reader of the model sees it, and carried across each new model.

// -- Crate Imports --
use crate::config::{EditorRecords, RecordKeys, RoutineEntries};
use crate::locale::TextKey;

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
}

/// What a step or command being made is so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftKind {
    /// A step opening a file, a folder or a link.
    OpenPath,
    OpenApp,
    Run,
    /// A step running a quick command, a Hexway action, or bringing a hive
    /// forward.
    StepCommand,
    StepAction,
    StepHive,
    /// A command of this kind, by its place in the kind choices.
    Command(usize),
}

impl DraftKind {
    /// Whether it is finished by picking from a list rather than typing.
    pub fn picks(self) -> bool {
        matches!(
            self,
            DraftKind::StepCommand
                | DraftKind::StepAction
                | DraftKind::StepHive
                | DraftKind::Command(2)
        )
    }
}

/// A list the hive editor opens under a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiveListing {
    AddWindow,
    Reopens,
}

/// The editors' own state: what is open and what is being made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorView {
    /// The routine or command open in the editor, by section.
    pub selected: Option<String>,
    /// The routine's step shown with its fields, by section.
    pub expanded: Option<String>,
    /// A step being made, before its required keys make it whole, and the
    /// step it lands after: `None` puts it at the end.
    pub draft: Option<DraftKind>,
    pub insert_after: Option<String>,
    /// The step whose "Add a step after" shows its kind chips, by section.
    pub after_chips: Option<String>,
    /// A hive editor list open: the windows to add, or the routines that
    /// reopen closed windows.
    pub listing: Option<HiveListing>,
    /// The first editor opened since Hexway started: the name's help says
    /// how changes save.
    pub first_open: bool,
    /// What the editor window holds, while the view is one; the routine or
    /// command it wrote while that was new; whether its record left the
    /// file; and whether the name of a routine not written yet was typed in.
    pub window: Option<super::RecordOpen>,
    pub made: Option<String>,
    pub gone: bool,
    pub named: bool,
    /// A command whose kind is changing, by its place in the kind choices.
    pub kind_change: Option<usize>,
    /// The step whose matcher an open window is being chosen for.
    pub capturing: Option<String>,
    /// The screen the layout stage shows, by its place in the model.
    pub stage_screen: usize,
    /// The layout stage's template, by its place in the templates.
    pub stage_template: usize,
    /// A record made from Start's "+ Add" lands as a tile on this page.
    pub pin_page: Option<usize>,
    /// A record made from the side panel's "+ Add" lands at its end.
    pub to_side: bool,
    /// The quick command being made becomes the one Terminal opens.
    pub for_terminal: bool,
    /// What is typed in the field of what is being made, or in an app
    /// field, which the apps list follows.
    pub filter: String,
    /// The step or command whose app is being picked, by section.
    pub choosing_app: Option<String>,
    /// The hive open in the hive editor, by id, and the member whose name
    /// field is open, by its id.
    pub hive: Option<String>,
    pub renaming: Option<String>,
}

/// Everything the editors show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorModel {
    pub records: EditorRecords,
    pub routines: Vec<EditorItem>,
    pub commands: Vec<EditorItem>,
    pub apps: Vec<AppChoice>,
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
