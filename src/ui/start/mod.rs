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
mod account;
mod activation;
mod all_apps;
mod app_faces;
mod app_results;
mod answers;
mod apps;
mod ask_layout;
mod band;
mod band_edit;
mod catalog;
mod commands;
mod confirm;
mod content;
mod drag;
mod drag_page;
mod draw;
mod edit;
mod events;
mod field_input;
mod flow;
mod folder_panel;
mod geometry;
mod group_layout;
mod home_keys;
mod icons;
mod keys;
mod label_layout;
mod layers;
mod layers_arrange;
mod layers_cue;
mod match_rank;
mod motion;
mod open;
mod picker;
mod pointer;
mod pointer_drag;
mod power_menu;
mod preview;
mod run_dialog;
mod start_copy;
mod start_menu_copy;
mod target;
mod tile_badges;
mod tile_face;
mod tiles;
mod tray_results;
mod window_results;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::{BarStyle, DockEdge, StartLayout};
use crate::locale::Catalog;
use crate::render::{LogicalRect, LogicalSize, MotionScale};
pub(in crate::ui) use catalog::action_glyph;
use catalog::ResultLine;
use confirm::Confirm;
pub(in crate::ui) use confirm::Arming;
use edit::Arrange;
use crate::ui::controls::TextEdit;
use motion::Motion;
use target::Target;

pub use account::{AccountView, AvatarPicture, OffReason, PowerRows, SessionRows};
pub use answers::AnswerSources;
pub use apps::{AppList, StartApp};
pub use commands::{
    AskAnswer, AskLine, BandItem, BandOffer, BandSlot, CommandContent, CommandKind, RunAsk,
    StartCommand,
};
pub use content::{StartActionEntry, StartContent, StartPlacement, StartSeam, StartWindow, TileStatus};
pub use draw::{LIFT_MARGIN, StartPainter, draw_start_shadow};
pub(in crate::ui) use draw::{PREMIUM_RADIUS, corner_strip, panel_shape};
pub use drag_page::Rendition;
pub use edit::{Landing, layout_notice_words};
pub use events::{
    AccountPickerEvent, Creation, PathKind, QuickbarChange, StartAction, StartButton, StartKey, StartKeyEvent,
    StartModifiers, StartOutcome, StartPointerEvent, StartRun,
};
pub use geometry::START_SIZE;
pub use app_faces::button_face;
pub use icons::{IconOf, IconRequest, page_icon_requests};
pub(crate) use icons::icon_key;
pub use tile_face::{PictureFit, picture_request};
pub use tiles::TileGlyph;
pub(in crate::ui) use picker::{CropDrag, STAGE_HEIGHT, STAGE_WIDTH, box_frame, dragged_focus, letterbox, zoom_at};

// #########
// # Start #
// #########

/// Start's state. One UI-thread value the application owns, drives through
/// input, and draws.
pub struct Start {
    catalog: &'static Catalog,
    style: BarStyle,
    layout: StartLayout,
    statuses: Vec<(String, TileStatus)>,
    actions: Vec<StartActionEntry>,
    apps: AppList,
    windows: Vec<StartWindow>,
    /// The person in the footer, and what goes with it.
    account: account::AccountState,
    seam: Option<StartSeam>,
    flush_edge: Option<DockEdge>,
    size: LogicalSize,
    // Home.
    page: usize,
    focus: Option<Target>,
    arrange: Arrange,
    // Results.
    query: TextEdit,
    /// Where the query and the name field drew their text, for the pointer.
    fields: field_input::FieldPointers,
    lines: Vec<ResultLine>,
    selected: Option<usize>,
    scroll: f32,
    /// Win+T's view: the Windows section with every window, the first
    /// selected; cleared by the first typed character.
    windows_view: bool,
    // Pointer and transients.
    hover: Option<Target>,
    pressed: Option<Target>,
    /// When the press of the click under way began.
    press_began: Option<Instant>,
    /// Enter is down: a confirm it opens waits for it to come up.
    enter_down: bool,
    /// The Enter that opened the account's or the power menu is still down:
    /// it runs no row until it comes up.
    menu_enter_held: bool,
    /// Windows' double-click time: a confirm a click opens under the
    /// pointer arms only after it.
    double_click: Duration,
    power_menu_open: bool,
    confirm: Option<Confirm>,
    /// Where each element was drawn last frame, so the pointer hits what is on
    /// screen.
    hits: Vec<(LogicalRect, Target)>,
    closing: bool,
    last_wheel: Option<Instant>,
    motion: Motion,
    /// The quick commands and routines, the band, a routine's run, and the
    /// ask before a run.
    runs: run_dialog::RunState,
    /// The image picker, and the pictures picked lately.
    picker: picker::PickerState,
    /// The zones and regional format date and time answers read, from the
    /// first open on.
    answer_sources: Option<AnswerSources>,
    /// The badges of the apps whose tiles show running.
    tile_badges: tile_badges::TileBadges,
}

impl Start {
    pub fn new(catalog: &'static Catalog) -> Start {
        Start {
            catalog,
            style: BarStyle::Premium,
            layout: StartLayout::default(),
            statuses: Vec::new(),
            actions: Vec::new(),
            apps: AppList::default(),
            windows: Vec::new(),
            account: account::AccountState::default(),
            seam: None,
            flush_edge: None,
            size: START_SIZE,
            page: 0,
            focus: None,
            arrange: Arrange::default(),
            query: TextEdit::default(),
            fields: field_input::FieldPointers::default(),
            lines: Vec::new(),
            selected: None,
            scroll: 0.0,
            windows_view: false,
            hover: None,
            pressed: None,
            press_began: None,
            enter_down: false,
            menu_enter_held: false,
            double_click: Duration::from_millis(500),
            power_menu_open: false,
            confirm: None,
            hits: Vec::new(),
            closing: false,
            last_wheel: None,
            motion: Motion::default(),
            runs: run_dialog::RunState::default(),
            picker: picker::PickerState::default(),
            answer_sources: None,
            tile_badges: tile_badges::TileBadges::default(),
        }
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

    /// Motion settings for the next frames, and Windows' double-click time.
    pub fn set_motion(&mut self, scale: MotionScale, caret_blink: Option<Duration>, double_click: Duration) {
        self.motion.scale = scale;
        self.motion.caret_blink = caret_blink;
        self.double_click = double_click;
        self.fields.pointer.set_double_click(double_click);
    }

    /// The next moment Start wants to be woken, if any.
    pub fn deadline(&self) -> Option<Instant> {
        let confirm = self.confirm.as_ref().and_then(Confirm::arms_at);
        let ask = self
            .runs
            .ask
            .as_ref()
            .and_then(|dialog| dialog.arming.as_ref().and_then(|arming| arming.arms_at()));
        [confirm, ask, self.arrange_deadline(), self.tip_deadline()]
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
        !self.query.is_empty() || self.windows_view
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod arrange_tests;
#[cfg(test)]
mod ask_tests;
#[cfg(test)]
mod confirm_tests;
#[cfg(test)]
mod field_input_tests;
#[cfg(test)]
mod grid_keys_tests;
#[cfg(test)]
mod page_delete_tests;
#[cfg(test)]
mod start_tests;
