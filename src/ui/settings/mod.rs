//! The settings window's state: the page shown and its scroll, the search, the
//! pointer and the focus, a field being typed in, a shortcut being recorded, an
//! inline confirm, the side panel list's menu and drag, the status line. A fresh model comes
//! after every change; the window holds no settings of its own. A choice applies
//! at once, a text field on Enter or when it loses the focus.

// Submodules.
mod account_layout_row;
#[cfg(test)]
mod account_layout_row_tests;
mod account_layout_thumb;
mod account_rows;
mod alignment_rows;
mod band_line_draw;
mod band_list;
mod band_menu;
mod band_model;
mod band_tools;
mod caption_mark;
mod capture;
mod capture_input;
mod clipboard_meter;
mod colours;
mod content;
mod content_draw;
mod control_size;
mod converter_input;
#[cfg(test)]
mod converter_key_tests;
mod converter_mode;
#[cfg(test)]
mod converter_picker_edge_tests;
mod converter_picker_input;
#[cfg(test)]
mod converter_picker_tests;
mod converter_rail_input;
mod converter_tool_input;
#[cfg(test)]
mod converter_bases_tests;
#[cfg(test)]
mod converter_tool_tests;
#[cfg(test)]
mod converter_rail_tests;
#[cfg(test)]
mod converter_search_tests;
#[cfg(test)]
mod converter_size_tests;
#[cfg(test)]
mod converter_window_tests;
pub mod copy;
#[cfg(test)]
mod copy_budget_tests;
#[cfg(test)]
mod dock_form_tests;
mod dock_room_picture;
mod dock_room_row;
#[cfg(test)]
mod dock_room_row_tests;
mod dock_rows;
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
mod history_mode;
mod hotkey_target;
mod inline_confirm;
mod keys;
mod language_row;
mod layers;
mod layout;
mod layout_parts;
mod lines_draw;
mod review_lines;
mod look_rows;
mod model;
mod module_rows;
mod module_history_colours;
#[cfg(test)]
mod module_history_colours_tests;
mod module_history_focus;
mod module_history_input;
mod module_history_mode;
mod module_history_picks;
mod module_history_removal;
#[cfg(test)]
mod module_history_removal_edge_tests;
#[cfg(test)]
mod module_history_removal_tests;
#[cfg(test)]
mod module_history_edge_tests;
#[cfg(test)]
mod module_history_pick_tests;
#[cfg(test)]
mod module_history_dock_tests;
#[cfg(test)]
mod module_history_sheet_tests;
mod module_history_pointer;
#[cfg(test)]
mod module_history_list_tests;
#[cfg(test)]
mod module_history_window_tests;
mod nav_input;
mod modules_page;
mod navigation;
#[cfg(test)]
mod notch_size_row_tests;
mod other_rows;
mod outcome;
mod page_words;
mod pages;
mod picture_cells;
mod pictures;
mod pointer;
mod radio_lines;
mod rail_draw;
mod record;
mod rail_items;
mod result_label;
mod results_layout;
mod ring_page;
mod row_confirm;
mod row_controls;
mod start_rows;
mod edge_cross;
mod row_draw;
mod row_extras;
mod row_hotkeys;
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
mod snap_field;
#[cfg(test)]
mod history_rows_tests;
mod snap_rows;
#[cfg(test)]
mod snap_rows_tests;
mod screen_values;
mod scroll_thumb;
mod search;
mod search_landing;
mod sheet;
mod shortcut_list;
mod status;
mod status_page;
mod style_rows;
mod target;
mod taskbar_page;
mod terminal_row;
mod text_menu;
mod trial_line;
mod update_page;
#[cfg(test)]
mod glass_harness;
#[cfg(test)]
mod glass_preset_tests;
#[cfg(test)]
mod glass_rows_tests;
#[cfg(test)]
mod glass_words_tests;
#[cfg(test)]
mod test_model;
mod values;
mod view_new;
mod view_state;

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{LogicalPoint, LogicalRect, LogicalSize, MotionScale};
use crate::ui::controls::{FieldShown, TextEdit, TextPointer};
use crate::ui::copy::Phrase;
use crate::ui::start::Arming;
use {band_list::BandEditing, capture::Capture, fields::FieldEdit, history::History};
use {layout::ContentLayout, rows::RowId, search::SearchHit, status::Status, target::Target};

#[cfg(test)]
pub(crate) use test_model::model as sample_settings;
pub use capture::{ChordKey, ChordKeyEvent};
pub use colours::{ColoursModel, GlassLook, GroundVerdict, SeedDraft};
pub use {converter_mode::ConverterAction, dock_rows::MagnifyRest, module_rows::{BoardAction, BoardFacts}, rows::LicenceFacts, update_page::UpdatesFacts};
pub use geometry::{CaptionLayout, RECORD_MINIMUM_SIZE, RECORD_SIZE, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
pub use layers::SettingsPainter;
pub use band_model::{BandCascade, BandChoice, BandLine, BandOffer, band_lines};
pub use model::{
    ClipboardSpace, ExportReview, FolderKind, FolderLine, HandoverFacts, HiveHotkey, ImportPreview, RememberedScreen, ScreenLine,
    ScreenToolsFacts, SettingsModel, SnapFacts, screen_number,
};
pub use outcome::{CaptionCommand, ColourAction, HotkeyTarget, RunAnswer, SettingsAction, SettingsOutcome, StepRow};
pub use {navigation::ModulesModel, pages::Page, pictures::PresetLook, review_lines::ReviewLine};
pub use ring_page::{RingAction, RingKind, RingLine, RingOffer, RingPageModel};
pub use screen_values::edge_name;
pub use shortcut_list::{Holder, LineSource, LineState, ListGroup, ShortcutLine, ShortcutsModel, WinKey};
pub use status_page::{CalendarFileLine, CalendarModel, TrayLine, WindowsTrayLine};
pub use taskbar_page::{TaskbarAction, TaskbarFacts, TaskbarState, WinKeySwitch, win_v_needs};
pub use terminal_row::{ShellLine, TerminalModel};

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
    /// The modules' list was closed on the page shown, whose visit opens it.
    list_closed_here: bool,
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
    /// The Making room picture that plays, since when.
    room_play: Option<(usize, std::time::Instant)>,
    /// The pictures of its choices, as painted.
    pictures: pictures::KeptPictures,
    pressed: Option<Target>,
    /// How far below the scroll thumb's top it was grabbed.
    thumb_grab: f32,
    focus: Option<Target>,
    beyond: content_draw::Beyond,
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
    /// The row a search result opened, until a frame puts the focus on it.
    landing: Option<RowId>,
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
    review_rows: review_lines::ReviewRows,
    /// The field's right-click menu, while it is open, and where its rows
    /// were drawn.
    text_menu: Option<text_menu::TextMenu>,
    text_menu_hits: Vec<(LogicalRect, Target)>,
    ring_input: ring_page::RingInput,
    /// What the colour history window remembers, when this view is one.
    history_state: Option<crate::ui::hexpick::HistoryState>,
    /// What the converter window holds, when this view is one.
    converter: Option<crate::ui::converter::ConverterState>,
    /// What the history window holds, when this view is one.
    modules: Option<crate::ui::module_history::HistoryWindowState>,
    /// The notes shown, when this view is the window with a version's notes.
    details: Option<update_page::DetailsWindow>,
    /// The module program hosting the window: its logo on the history
    /// window's caption; Hexway's own logo when none does.
    host_logo: Option<crate::ui::ModuleLogo>,
}
