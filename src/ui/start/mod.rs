//! Start: one surface with two modes in one fixed frame, beside the side
//! panel (the account, the person's actions, settings and power), which
//! stays through both. Home shows the tiles (the page header, the grid, the
//! page bar) or the list of every installed app; Results shows what the
//! query finds. The first character swaps Home for Results in the same
//! frame, and clearing the query shows Home exactly as it was left, since
//! nothing typed touches Home's state. Home and the side panel arrange too
//! (`edit`, `drag`, `side`), each change handed to the application as one
//! edit. Input folds into this state (`keys`, `pointer`), drawing reads it
//! (`draw`), and `layers` describes what moves on the compositor.

// Submodules.
mod account;
mod activation;
mod add_menu;
mod all_apps;
mod app_faces;
mod app_results;
mod answers;
mod apps;
mod ask_layout;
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
mod layers_veil;
mod match_rank;
mod motion;
mod open;
mod picker;
mod pointer;
mod pointer_drag;
mod pointer_drop;
mod power_menu;
mod preview;
mod run_dialog;
mod side;
mod side_keys;
mod side_panel;
mod side_runs;
mod start_copy;
mod start_menu_copy;
mod tab_panel;
mod target;
mod tile_badges;
mod tile_face;
mod tiles;
mod tray_results;
mod window_results;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::{BarStyle, DockEdge, PanelSide, StartLayout};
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
pub use self::{answers::AnswerSources, apps::{AppList, StartApp}};
pub use commands::{AskAnswer, AskLine, CommandContent, CommandKind, RunAsk, SideList, SideOffer, SideSlot, SideTarget, StartCommand};
pub use side::SideAction;
pub use content::{StartActionEntry, StartContent, StartPlacement, StartSeam, StartWindow, TileStatus};
pub use draw::{LIFT_MARGIN, StartPainter, draw_start_shadow};
pub(in crate::ui) use draw::{PREMIUM_RADIUS, corner_strip, panel_shape};
pub use drag_page::Rendition;
pub use edit::{Landing, layout_notice_words};
pub use events::{
    AccountPickerEvent, Creation, PathKind, SideChange, StartAction, StartButton, StartKey, StartKeyEvent,
    StartModifiers, StartOutcome, StartPointerEvent, StartRun,
};
pub use self::{app_faces::button_face, geometry::{START_SIZE, rows_within, start_size}};
pub use icons::{IconOf, IconRequest, page_icon_requests};
pub(crate) use icons::icon_key;
pub use self::{tile_face::{PictureFit, picture_request}, tiles::TileGlyph};
pub(in crate::ui) use picker::{CropDrag, STAGE_HEIGHT, STAGE_WIDTH, box_frame, dragged_focus, letterbox, zoom_at};

/// The glyph a tile shows, for the logo's tests outside Start.
#[cfg(test)]
pub(in crate::ui) use tiles::tile_glyph;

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
    /// The person at the side panel's head, and what goes with it.
    account: account::AccountState,
    seam: Option<StartSeam>,
    flush_edge: Option<DockEdge>,
    size: LogicalSize,
    /// The side the side panel runs down, and its action rows whose names
    /// it trimmed at the last frame.
    side: PanelSide,
    side_trimmed: Vec<Target>,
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
    pointer: Option<crate::render::LogicalPoint>,
    pressed: Option<Target>,
    /// When the press of the click under way began.
    press_began: Option<Instant>,
    /// Enter is down: a confirm it opens waits for it to come up.
    enter_down: bool,
    /// Shift was held at the click or the key now being answered.
    activation_shift: bool,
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
    /// The quick commands and routines, the side panel's items, a routine's
    /// run, and the ask before a run.
    runs: run_dialog::RunState,
    /// The image picker, and the pictures picked lately.
    picker: picker::PickerState,
    /// The zones and regional format date and time answers read, from the
    /// first open on.
    answer_sources: Option<AnswerSources>,
    /// The badges of the apps whose tiles show running.
    tile_badges: tile_badges::TileBadges,
    /// The tab each panel shows, and the strips as last drawn.
    panels: tab_panel::Panels,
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
            side: PanelSide::default(),
            side_trimmed: Vec::new(),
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
            pointer: None,
            pressed: None,
            press_began: None,
            enter_down: false,
            activation_shift: false,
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
            panels: tab_panel::Panels::default(),
        }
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
mod hover_veil_tests;
#[cfg(test)]
mod label_size_tests;
#[cfg(test)]
mod page_bleed_tests;
#[cfg(test)]
mod page_delete_tests;
#[cfg(test)]
mod side_keys_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod visiting_tests;
