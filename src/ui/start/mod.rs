//! Start: one surface with two modes in one fixed frame. Home shows the tiles
//! (the band of quick actions, the page header, the grid, the footer) or the
//! list of every installed app; Results shows what the query finds. The first
//! character swaps Home for Results in the same frame, and clearing the query
//! shows Home exactly as it was left, since nothing typed touches Home's
//! state. Home arranges too: edit mode, drags, folders and pages (`edit`,
//! `drag`), each change handed to the application as one layout edit. Input
//! folds into this state (`keys`, `pointer`), drawing reads it (`draw`), and
//! `layers` describes what moves on the compositor.

// Submodules.
mod activation;
mod all_apps;
mod answers;
mod apps;
mod catalog;
mod confirm;
mod drag;
mod drag_page;
mod draw;
mod edit;
mod events;
mod flow;
mod folder_panel;
mod geometry;
mod home_keys;
mod icons;
mod keys;
mod layers;
mod layers_arrange;
mod motion;
mod pointer;
mod pointer_drag;
mod preview;
mod query;
mod target;
mod tiles;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::{BarStyle, DockEdge, StartLayout};
use crate::render::{LogicalRect, LogicalSize, MotionScale};
use crate::ui::widget::QuickAction;
use catalog::ResultLine;
use confirm::Confirm;
use edit::Arrange;
use motion::Motion;
use query::Query;
use target::Target;

pub use apps::{AppList, StartApp};
pub use draw::{LIFT_MARGIN, StartPainter, draw_start_shadow};
pub use edit::{Landing, Rendition};
pub use events::{
    StartAction, StartButton, StartKey, StartKeyEvent, StartModifiers, StartOutcome,
    StartPointerEvent, StartRun,
};
pub use geometry::START_SIZE;
pub use icons::{IconOf, IconRequest, page_icon_requests};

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
}

/// Whether a path tile's target was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileStatus {
    Missing,
    DriveUnavailable,
}

// #########
// # Start #
// #########

/// Start's state. One UI-thread value the application owns, drives through
/// input, and draws.
pub struct Start {
    style: BarStyle,
    layout: StartLayout,
    statuses: Vec<(String, TileStatus)>,
    actions: Vec<StartActionEntry>,
    apps: AppList,
    user_name: String,
    seam: Option<StartSeam>,
    flush_edge: Option<DockEdge>,
    size: LogicalSize,
    // Home.
    page: usize,
    focus: Option<Target>,
    arrange: Arrange,
    // Results.
    query: Query,
    lines: Vec<ResultLine>,
    selected: Option<usize>,
    scroll: f32,
    // Pointer and transients.
    hover: Option<Target>,
    pressed: Option<Target>,
    /// When the press of the click under way began.
    press_began: Option<Instant>,
    /// Enter is down: a confirm it opens waits for it to come up.
    enter_down: bool,
    power_menu_open: bool,
    confirm: Option<Confirm>,
    /// Where each element was drawn last frame, so the pointer hits what is on
    /// screen.
    hits: Vec<(LogicalRect, Target)>,
    closing: bool,
    last_wheel: Option<Instant>,
    motion: Motion,
}

impl Start {
    pub fn new(user_name: String) -> Start {
        Start {
            style: BarStyle::Premium,
            layout: StartLayout { pages: Vec::new() },
            statuses: Vec::new(),
            actions: Vec::new(),
            apps: AppList::default(),
            user_name,
            seam: None,
            flush_edge: None,
            size: START_SIZE,
            page: 0,
            focus: None,
            arrange: Arrange::default(),
            query: Query::default(),
            lines: Vec::new(),
            selected: None,
            scroll: 0.0,
            hover: None,
            pressed: None,
            press_began: None,
            enter_down: false,
            power_menu_open: false,
            confirm: None,
            hits: Vec::new(),
            closing: false,
            last_wheel: None,
            motion: Motion::default(),
        }
    }

    /// Prepare one open: the content, the look, where Start sits, and a fresh
    /// state (first page, no query, caret in search, out of edit mode). The
    /// sweep and the caret start again.
    pub fn prepare_open(&mut self, content: StartContent, placement: StartPlacement) {
        let StartContent {
            layout,
            actions,
            style,
            lock_layout,
            lock_layout_in_config,
        } = content;
        self.layout = layout;
        apps::name_app_tiles(&mut self.layout, &self.apps);
        self.actions = actions;
        self.style = style;
        self.size = placement.size;
        self.seam = placement.seam;
        self.flush_edge = placement.flush_edge;
        self.page = 0;
        self.focus = None;
        self.arrange.reset_for_open();
        self.arrange.layout_locked = lock_layout;
        self.arrange.lock_set_in_config = lock_layout_in_config;
        self.query.clear();
        self.lines.clear();
        self.selected = None;
        self.scroll = 0.0;
        self.hover = None;
        self.pressed = None;
        self.press_began = None;
        self.enter_down = false;
        self.power_menu_open = false;
        self.confirm = None;
        self.closing = false;
        self.last_wheel = None;
        self.motion.on_open();
    }

    /// The paths of the path tiles, to probe.
    pub fn tile_paths(&self) -> Vec<String> {
        tiles::paths_of(&self.layout)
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

    /// The installed apps, after an enumeration.
    pub fn set_apps(&mut self, apps: AppList) -> bool {
        let changed = apps != self.apps;
        self.apps = apps;
        if !changed {
            return false;
        }
        apps::name_app_tiles(&mut self.layout, &self.apps);
        self.motion.page_changed_in_place();
        if self.in_results() {
            self.refilter();
        }
        true
    }

    /// Start is closing: input is ignored until it hides.
    pub fn begin_closing(&mut self) {
        self.closing = true;
        self.power_menu_open = false;
        self.confirm = None;
    }

    /// Motion settings for the next frames.
    pub fn set_motion(&mut self, scale: MotionScale, caret_blink: Option<Duration>) {
        self.motion.scale = scale;
        self.motion.caret_blink = caret_blink;
    }

    /// The next moment Start wants to be woken, if any.
    pub fn deadline(&self) -> Option<Instant> {
        let confirm = self.confirm.as_ref().and_then(Confirm::arms_at);
        [confirm, self.arrange_deadline()]
            .into_iter()
            .flatten()
            .min()
    }

    /// The moment Start asked for came: what it shows may have armed, a dwell
    /// may have fired.
    pub fn on_deadline(&mut self) -> StartOutcome {
        self.on_deadline_at(Instant::now())
    }

    fn page_count(&self) -> usize {
        self.layout.pages.len() + usize::from(self.arrange.drag_added_page())
    }

    fn in_results(&self) -> bool {
        !self.query.is_empty()
    }
}

/// What Start shows, built by the application from the settings.
pub struct StartContent {
    pub layout: StartLayout,
    pub actions: Vec<StartActionEntry>,
    pub style: BarStyle,
    /// Lock Start layout, and whether `config.ini` sets it.
    pub lock_layout: bool,
    pub lock_layout_in_config: bool,
}

/// Where Start opens: its size, the seam toward a docked bar, and the side it
/// sits flush against, whose corners stay square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartPlacement {
    pub size: LogicalSize,
    pub seam: Option<StartSeam>,
    pub flush_edge: Option<DockEdge>,
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod arrange_tests;
#[cfg(test)]
mod confirm_tests;
#[cfg(test)]
mod start_tests;
