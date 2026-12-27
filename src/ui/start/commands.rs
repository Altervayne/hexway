//! Quick commands and routines as Start shows them: on the side panel, as
//! tiles, and in the Commands section of results, each with the glyph of its kind
//! and one line saying what it does. The application builds them from the
//! records at each open; what running one needs (asking first, trusting it)
//! is the application's to decide, and the ask it sends shows here
//! (`run_dialog`).

// -- Crate Imports --
use super::{Start, StartAction, StartOutcome, StartRun};
use crate::config::{LauncherEntry, Module, ModuleSet, TileTarget};
use crate::render::Glyph;
use crate::ui::glyphs::{glyph_edit, glyph_set};
use crate::ui::run_chip::RoutineProgress;
use crate::ui::widget::QuickAction;

/// What a quick command is, for its glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandKind {
    /// Opens a file or a folder.
    Open,
    /// Opens a link.
    Link,
    /// Opens an installed app.
    App,
    Run,
    /// A Hexway action, with its glyph's action when this build has one.
    Action(Option<QuickAction>),
    Search,
    Routine,
}

impl CommandKind {
    /// The glyph a command of this kind shows.
    pub(super) fn glyph(self) -> &'static Glyph {
        match self {
            CommandKind::Open => &glyph_set::PAGE,
            CommandKind::Link => &glyph_set::GLOBE,
            CommandKind::App => &glyph_set::APPS,
            CommandKind::Run => &glyph_set::PROMPT,
            CommandKind::Action(Some(action)) => super::catalog::action_glyph(action),
            CommandKind::Action(None) => &glyph_set::BOLT,
            CommandKind::Search => &glyph_set::SEARCH,
            CommandKind::Routine => &glyph_set::SEQUENCE,
        }
    }
}

/// A quick command or a routine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartCommand {
    /// `command.<id>` or `routine.<id>`, as a target.
    pub target: TileTarget,
    pub name: String,
    /// What it does: "Opens F:\Dev\hexway", "3 steps: Code, Terminal, wait".
    pub line: String,
    pub kind: CommandKind,
    /// A routine's step count, for its station strip.
    pub steps: usize,
    /// It can run: a routine with a step this build cannot read cannot.
    pub usable: bool,
    /// A search command's query: running it types this in Start's search.
    pub search: Option<String>,
    /// The file or folder an opening command opens, as written.
    pub path: Option<String>,
    /// The installed app an app command opens, by its AppsFolder name.
    pub app: Option<String>,
}

/// What an item of the side panel runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideTarget {
    /// A Hexway action, with the name it shows.
    Action {
        label: String,
        action: QuickAction,
    },
    /// A quick command or routine, by target: it shows its record's name.
    Command(TileTarget),
}

/// One item of the side panel as Start shows it, in the settings' order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideSlot {
    /// An icon and its name, the panel's width.
    Action(SideTarget),
    /// Icons alone, side by side, each named in a tip.
    Icons(Vec<SideTarget>),
    Divider,
}

/// Which list of the side panel's "+ Add" a built-in action is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideList {
    /// Windows' places: the person's folders, This PC, the Recycle Bin.
    Places,
    Tools,
}

/// A built-in action the side panel's "+ Add" offers: the entry it writes,
/// what it shows, and its list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideOffer {
    pub entry: crate::config::BandEntry,
    pub target: SideTarget,
    pub list: SideList,
}

/// What Start offers to run beside the tiles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandContent {
    /// The side panel's items, between the account and power.
    pub side: Vec<SideSlot>,
    /// The built-in actions the side panel does not hold, in "+ Add"'s order.
    pub side_offers: Vec<SideOffer>,
    /// What the side panel's entries run, as tiles name it, so a tile the
    /// panel holds already is refused as it is dragged over.
    pub side_held: Vec<TileTarget>,
    /// `config.ini` sets the side panel, so nothing in Start changes it.
    pub side_locked: bool,
    /// `config.ini` sets the side of Start the panel runs down.
    pub side_fixed: bool,
    pub commands: Vec<StartCommand>,
    /// What was opened lately, most recent first: results rank it first.
    pub recent: Vec<TileTarget>,
    /// The paths the commands open that were last found to be folders.
    pub folders: Vec<String>,
    /// The modules not added: what needs one shows dimmed, and says so.
    pub not_added: ModuleSet,
    /// The `config.ini` launchers, for what a launcher's tile opens.
    pub launchers: Vec<LauncherEntry>,
}

impl CommandContent {
    /// The command or routine a target names.
    pub(super) fn find(&self, target: &TileTarget) -> Option<&StartCommand> {
        self.commands
            .iter()
            .find(|command| command.target == *target)
    }

    /// The module `command`'s action waits for, not added.
    pub(super) fn lacks(&self, command: &StartCommand) -> Option<Module> {
        match command.kind {
            CommandKind::Action(Some(action)) => action.needs().lacks(self.not_added),
            _ => None,
        }
    }

    /// The glyph `command` shows: a folder for one that opens a folder.
    pub(super) fn glyph(&self, command: &StartCommand) -> &'static Glyph {
        let folder = command.path.as_ref().is_some_and(|path| self.folders.contains(path));
        match command.kind {
            CommandKind::Open if folder => &glyph_edit::FOLDER,
            kind => kind.glyph(),
        }
    }
}

// #######
// # Ask #
// #######

/// One numbered line of an ask: a step in full, red when it cannot be
/// undone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskLine {
    pub text: String,
    pub critical: bool,
}

/// What Start asks before a run: the application sends it when what is about
/// to run is not trusted on this machine, cannot be undone, or asks every
/// time.
#[derive(Clone, Debug, PartialEq)]
pub struct RunAsk {
    /// "Run Start work?"
    pub title: String,
    /// The name the title asks about, trimmed first when the title is long.
    pub name: String,
    /// "It will do all of this, in order:", or why it asks.
    pub intro: String,
    pub lines: Vec<AskLine>,
    /// It offers Trust beside Run once.
    pub offers_trust: bool,
    /// The records it asks about, with the fingerprint of what they ran when
    /// shown: an answer trusts exactly what was shown.
    pub trust: Vec<(String, String)>,
    /// The run it asks about, handed back with the answer.
    pub run: super::StartRun,
}

/// How an ask was answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskAnswer {
    /// Run it this time: as asked, or trusted for this session only.
    RunOnce,
    /// Trust it on this machine, then run it.
    Trust,
}

impl Start {
    /// What the file makes now, after a change made while Start is open: the
    /// layout, landing as `landing` says, and the quick commands, routines
    /// and side panel, in place. Start stays open, in edit mode when it was.
    pub fn show_changes(
        &mut self,
        layout: crate::config::StartLayout,
        commands: CommandContent,
        landing: super::Landing,
        now: std::time::Instant,
    ) {
        self.set_commands(commands);
        self.set_layout(layout, landing, now);
    }

    /// The quick commands, routines and side panel as the settings hold them
    /// now. Reports whether that changed; a change the panel shows lands the
    /// focus where its edit said, and one it refused lands nowhere.
    fn set_commands(&mut self, commands: CommandContent) -> bool {
        if commands == self.runs.commands {
            self.arrange.side_landing = None;
            return false;
        }
        self.runs.commands = commands;
        self.land_side_focus();
        true
    }

    /// Run the side panel down `side` of Start.
    pub fn set_side(&mut self, side: crate::config::PanelSide) {
        if side != self.side {
            self.side = side;
            self.hover = None;
            self.motion.page_changed_in_place();
        }
    }

    /// The routine running, or the one that stopped on a failure, for its
    /// tile. Reports whether that changed.
    pub fn set_routine_progress(&mut self, progress: Option<RoutineProgress>) -> bool {
        if progress == self.runs.progress {
            return false;
        }
        self.runs.progress = progress;
        self.motion.page_changed_in_place();
        true
    }

    /// What activating a quick command or a routine does: a search types its
    /// query here and runs nothing; an action whose module is not added goes
    /// straight to where that is said, asking and remembering nothing;
    /// anything else is asked of the application.
    pub fn run_command(&mut self, target: &TileTarget) -> StartOutcome {
        let action = match self.runs.commands.find(target) {
            Some(StartCommand { kind: CommandKind::Action(Some(action)), .. })
                if action.needs().lacks(self.runs.commands.not_added).is_some() =>
            {
                StartAction::Run(StartRun::Quick(*action))
            }
            Some(command) => match &command.search {
                Some(query) => {
                    let query = query.clone();
                    self.close_menu();
                    self.query.clear();
                    self.query.insert(&query);
                    return self.after_query_edit(true);
                }
                None if command.usable => StartAction::Run(StartRun::Command {
                    target: target.clone(),
                    label: command.name.clone(),
                }),
                None => StartAction::CannotRun(command.name.clone()),
            },
            None => StartAction::None,
        };
        StartOutcome::action(action)
    }
}
