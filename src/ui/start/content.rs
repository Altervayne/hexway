//! What the application hands Start: the content it shows at each open (the
//! layout, the actions results offer, the quick commands and routines, the
//! side panel and its side, the account), where it opens, what the probes
//! found of path tiles and of the paths quick commands open, and the
//! installed apps as each enumeration lists them.

// -- Crate Imports --
use super::answers::AnswerSources;
use super::apps::{AppList, name_app_tiles};
use super::commands::CommandContent;
use super::icons::IconOf;
use super::tiles::paths_of;
use super::Start;
use crate::config::{AccountLayout, BarStyle, DockEdge, NotchSize, PanelSide, StartLayout, TileTarget};
use crate::locale::Catalog;
use crate::render::LogicalSize;
use crate::ui::widget::QuickAction;

impl Start {
    /// The paths to probe: the path tiles', then those the quick commands
    /// open.
    pub fn paths_to_probe(&self) -> Vec<String> {
        let mut paths = paths_of(&self.layout);
        for path in self.command_paths() {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        paths
    }

    /// The paths the quick commands open.
    pub fn command_paths(&self) -> Vec<String> {
        self.runs.commands.commands.iter().filter_map(|command| command.path.clone()).collect()
    }

    /// Show the commands that open one of `folders` with a folder. Returns
    /// whether that changed.
    pub fn set_folders(&mut self, folders: Vec<String>) -> bool {
        if folders == self.runs.commands.folders {
            return false;
        }
        self.runs.commands.folders = folders;
        self.motion.page_changed_in_place();
        true
    }

    /// Mark path tiles whose target was found missing.
    pub fn set_statuses(&mut self, statuses: Vec<(String, TileStatus)>) -> bool {
        let changed = statuses != self.statuses;
        self.statuses = statuses;
        if changed {
            self.motion.page_changed_in_place();
        }
        changed
    }

    /// The installed apps as last handed over.
    pub fn app_list(&self) -> &AppList {
        &self.apps
    }

    /// The installed apps, after an enumeration or a change in what a tile
    /// whose app is gone shows.
    pub fn set_apps(&mut self, apps: AppList) -> bool {
        let changed = apps != self.apps;
        self.apps = apps;
        if !changed {
            return false;
        }
        name_app_tiles(&mut self.layout, &self.apps);
        self.motion.page_changed_in_place();
        if self.in_results() {
            self.refilter();
        }
        true
    }
}

// ###########
// # Context #
// ###########

/// The short accent line where Start meets a docked bar: the bar's edge and the
/// line's centre along it, in Start-local DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartSeam {
    pub edge: DockEdge,
    pub center: f32,
}

/// A built-in action Start offers in results.
#[derive(Clone, Debug, PartialEq)]
pub struct StartActionEntry {
    pub label: String,
    pub action: QuickAction,
    /// The inline confirm's question, for an action that cannot be undone.
    pub confirm: Option<String>,
    /// More words results find it by, after a match of its name.
    pub keywords: String,
    /// What the line under its name says instead of "Hexway action": how what
    /// it opens stands.
    pub note: Option<String>,
}

/// Whether a path tile's target was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileStatus {
    Missing,
    DriveUnavailable,
}

/// An open window on this desktop, as Start lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartWindow {
    /// The window, as the application knows it.
    pub id: u64,
    pub title: String,
    pub app_name: String,
    /// The app's group: "New window" launches it again.
    pub app: u64,
    pub icon: Option<IconOf>,
    pub initial: char,
    /// The targets of the tiles and results that switch to it.
    pub targets: Vec<TileTarget>,
    /// Whether the app can be launched again from here.
    pub launchable: bool,
    /// It is the active window.
    pub active: bool,
    /// It asked for attention.
    pub attention: bool,
}

/// What Start shows, built by the application from the settings.
pub struct StartContent {
    /// The language Start's words are in for this open.
    pub catalog: &'static Catalog,
    pub layout: StartLayout,
    pub actions: Vec<StartActionEntry>,
    pub style: BarStyle,
    /// The side the side panel runs down.
    pub side: PanelSide,
    /// Lock Start layout, and whether `config.ini` sets it.
    pub lock_layout: bool,
    pub lock_layout_in_config: bool,
    /// The quick commands, the routines and the side panel's items.
    pub commands: CommandContent,
    /// The open windows on this desktop, apps in their order, each app's
    /// windows together.
    pub windows: Vec<StartWindow>,
    /// The zones and regional format date and time answers read.
    pub answer_sources: AnswerSources,
    /// The person at the side panel's head.
    pub account: super::AccountView,
}

/// Where Start opens: its size, the seam toward a docked bar, the side it
/// sits flush against, whose corners stay square, and the account layout it
/// draws there with the notch's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartPlacement {
    pub size: LogicalSize,
    pub seam: Option<StartSeam>,
    pub flush_edge: Option<DockEdge>,
    /// The chosen layout as the bar Start opens from and the screen allow it.
    pub account_layout: AccountLayout,
    /// How large the notch's picture is.
    pub notch_size: NotchSize,
}
