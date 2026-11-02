//! The editors' own state: which record is open, which step is expanded and
//! what a new step or command is so far, kept beside the model so every reader
//! of it sees it, and carried across each new model.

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
