//! The settings window's state: the page shown and its scroll, the search, the
//! pointer and the focus, a field being typed in, a shortcut being recorded, an
//! inline confirm, the side panel list's menu and drag, the status line. A fresh model comes
//! after every change; the window holds no settings of its own. A choice applies
//! at once, a text field on Enter or when it loses the focus.

// Submodules.
mod account_rows;
mod alignment_rows;
mod band_line_draw;
mod band_list;
mod band_menu;
mod band_model;
mod band_tools;
mod capture;
mod capture_input;
mod colours;
mod content;
mod content_draw;
mod control_size;
pub mod copy;
#[cfg(test)]
mod copy_budget_tests;
pub mod editor;
mod field_input;
mod fields;
mod focus;
mod frame_draw;
mod get_started;
mod geometry;
mod head_layout;
mod header_draw;
mod history;
mod inline_confirm;
mod keys;
mod language_row;
mod layers;
mod layout;
mod lines_draw;
mod look_rows;
mod model;
mod nav_input;
mod navigation;
mod other_rows;
mod outcome;
mod page_words;
mod pages;
mod pointer;
mod radio_lines;
mod rail_draw;
mod record;
mod rail_items;
mod result_label;
mod results_layout;
mod row_controls;
mod edge_cross;
mod row_draw;
mod row_extras;
mod row_input;
mod row_layout;
mod row_rule;
mod row_state_draw;
mod row_value;
mod rows;
mod scope_layout;
mod screen_map_draw;
mod screen_rows;
mod screen_select;
mod screen_text;
mod screen_values;
mod scroll_thumb;
mod search;
mod sheet;
mod status;
mod status_page;
mod target;
mod taskbar_page;
mod terminal_row;
mod text_menu;
mod trial_line;
#[cfg(test)]
mod test_model;
mod values;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{LogicalPoint, LogicalRect, LogicalSize, MotionScale};
use crate::ui::controls::{FieldShown, TextEdit, TextPointer};
use crate::ui::copy::Phrase;
use crate::ui::start::Arming;
use {band_list::BandEditing, capture::Capture, fields::FieldEdit, geometry::Regions, history::{History, Step}};
use {layout::ContentLayout, rows::RowId, search::SearchHit, status::Status, target::Target};

pub use {capture::{ChordKey, ChordKeyEvent}, colours::SeedDraft};
pub use {geometry::{RECORD_MINIMUM_SIZE, RECORD_SIZE, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE}, layers::SettingsPainter};
pub use band_model::{BandCascade, BandChoice, BandLine, BandOffer, band_lines};
pub use model::{
    ExportReview, FolderKind, FolderLine, HandoverFacts, HiveHotkey, ImportPreview, RememberedScreen, ScreenLine,
    SettingsModel, screen_number,
};
pub use outcome::{CaptionCommand, HotkeyTarget, RunAnswer, SettingsAction, SettingsOutcome, StepRow};
pub use {pages::Page, screen_values::edge_name, status_page::{CalendarFileLine, CalendarModel, TrayLine, WindowsTrayLine}};
pub use taskbar_page::{TaskbarAction, TaskbarFacts, TaskbarState, WinKeySwitch};
pub use terminal_row::{ShellLine, TerminalModel};

/// Where the caption's parts sit, for the window's hit test.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptionLayout {
    pub height: f32,
    /// Minimize, maximize or restore, close.
    pub buttons: [LogicalRect; 3],
    /// Controls drawn in the caption, which take clicks rather than drag.
    pub controls: Vec<LogicalRect>,
}

/// The settings window's state.
pub struct SettingsView {
    /// The language the window draws in.
    catalog: &'static Catalog,
    style: BarStyle,
    size: LogicalSize,
    model: SettingsModel,
    page: Page,
    /// Where Back and Forward go; the first step is replaced until the
    /// person first acts in the window.
    history: History,
    fresh: bool,
    /// The rail's own scroll and how far it goes, as last drawn, and whether
    /// the next frame scrolls the page shown into view there.
    rail_scroll: f32,
    rail_limit: f32,
    rail_reveal: bool,
    /// Where the pointer last moved, so the wheel scrolls what it is over.
    pointer_at: Option<LogicalPoint>,
    /// The screen the Screens page sets up, by device name.
    selected: Option<String>,
    scroll: f32,
    layout: ContentLayout,
    hits: Vec<(LogicalRect, Target)>,
    /// The apps list as last drawn, by parsing name, which a pick goes by.
    listed_apps: Option<Vec<String>>,
    hover: Option<Target>,
    pressed: Option<Target>,
    focus: Option<Target>,
    active: bool,
    maximized: bool,
    search: TextEdit,
    search_hits: Vec<SearchHit>,
    field: Option<FieldEdit>,
    capture: Option<Capture>,
    confirm: Option<(RowId, Arming)>,
    sheet: Option<sheet::SheetOwner>,
    /// A refusal under a row, and the chord "Use it here instead" would take.
    note: Option<(RowId, Phrase)>,
    swap: Option<(RowId, crate::config::HotkeyChord)>,
    status: Option<Status>,
    band: BandEditing,
    colours: colours::ColoursState,
    /// The row a search result or a note leads to, scrolled to at the next layout.
    pending_row: Option<RowId>,
    /// A row kept in place across the next layout: its id, its top less the scroll.
    anchor: Option<(RowId, f32)>,
    /// The row the last recording was for, where a refusal is said.
    last_captured: Option<RowId>,
    /// Whether the focus shows: after a key moves it, not after a click.
    focus_visible: bool,
    /// The field being typed in as last drawn: its caret and its text's place.
    caret: Option<FieldShown>,
    caret_generation: u64,
    caret_blink: Option<Duration>,
    motion_scale: MotionScale,
    /// A press placing the caret or selecting in the field being typed in.
    text_pointer: TextPointer,
    /// The field's right-click menu, while it is open, and where its rows
    /// were drawn.
    text_menu: Option<text_menu::TextMenu>,
    text_menu_hits: Vec<(LogicalRect, Target)>,
}

impl SettingsView {
    /// The window's state over `model`, on Appearance, the focus on the rail.
    pub fn new(model: SettingsModel, style: BarStyle, catalog: &'static Catalog) -> SettingsView {
        SettingsView {
            catalog,
            style,
            size: SETTINGS_SIZE,
            model,
            page: Page::Appearance,
            history: History::new(Step::page(Page::Appearance, Some(Target::Nav(Page::Appearance)))),
            fresh: true,
            rail_scroll: 0.0,
            rail_limit: 0.0,
            rail_reveal: true,
            pointer_at: None,
            selected: None,
            scroll: 0.0,
            layout: ContentLayout::default(),
            hits: Vec::new(),
            listed_apps: None,
            hover: None,
            pressed: None,
            focus: Some(Target::Nav(Page::Appearance)),
            active: true,
            maximized: false,
            search: TextEdit::default(),
            search_hits: Vec::new(),
            field: None,
            capture: None,
            confirm: None,
            sheet: None,
            note: None,
            swap: None,
            status: None,
            band: BandEditing::default(),
            colours: colours::ColoursState::default(),
            pending_row: None,
            anchor: None,
            last_captured: None,
            focus_visible: false,
            caret: None,
            caret_generation: 0,
            caret_blink: None,
            motion_scale: MotionScale::Full,
            text_pointer: TextPointer::default(),
            text_menu: None,
            text_menu_hits: Vec::new(),
        }
    }

    /// Take a fresh model. A field whose row `config.ini` now locks loses
    /// what was typed in it, and says so.
    pub fn set_model(&mut self, mut model: SettingsModel) {
        model.editor.keep_view(std::mem::take(&mut self.model.editor.view));
        self.model = model;
        self.follow_screens();
        self.follow_record();
        let locked = self
            .field
            .as_ref()
            .and_then(|field| field.row)
            .and_then(rows::spec_of)
            .and_then(|spec| spec.key)
            .is_some_and(|key| self.model.settings.is_locked(key));
        if locked {
            self.field = None;
            self.announce(Phrase::new(copy::NOW_SET_BY_CONFIG), None, Instant::now());
        }
    }

    pub fn set_style(&mut self, style: BarStyle) -> bool {
        std::mem::replace(&mut self.style, style) != style
    }

    pub fn set_size(&mut self, size: LogicalSize) {
        self.size = size;
    }

    /// Whether the window is in front and whether it is maximized; returns
    /// whether that changed what it draws.
    pub fn set_window_state(&mut self, active: bool, maximized: bool) -> bool {
        let changed = self.active != active || self.maximized != maximized;
        self.active = active;
        self.maximized = maximized;
        changed
    }

    /// How Hexway animates, the caret's blink, and Windows' double-click
    /// time.
    pub fn set_motion(&mut self, scale: MotionScale, caret_blink: Option<Duration>, double_click: Duration) {
        self.motion_scale = scale;
        self.caret_blink = caret_blink;
        self.text_pointer.set_double_click(double_click);
    }

    /// Whether a shortcut is being recorded.
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }

    /// The caret of the field being typed in, in window DIPs.
    pub fn caret(&self) -> Option<LogicalRect> {
        self.caret.as_ref().map(|shown| shown.caret)
    }

    /// Whether `target` draws as holding the keyboard focus.
    pub(in crate::ui) fn shows_focus(&self, target: Target) -> bool {
        self.focus_visible && self.focus == Some(target)
    }

    fn regions(&self) -> Regions {
        match self.page {
            Page::Record => Regions::record(self.size),
            _ => Regions::of(self.size),
        }
    }
}
