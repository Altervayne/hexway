//! What the pointer or the keyboard can land on in the settings window. Each
//! frame records where every target sits, so a click hits what was drawn.

// -- Crate Imports --
use super::outcome::CaptionCommand;
use crate::config::{DockEdge, Module};
use super::pages::Page;
use super::rows::RowId;

/// A part of the settings window that answers input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Target {
    Caption(CaptionCommand),
    /// The title bar's Back.
    Back,
    Undo,
    Redo,
    Search,
    Nav(Page),
    /// The chevron that opens and closes a page's list in the rail.
    Fold(Page),
    /// The header's parent page.
    Crumb(Page),
    /// The button on a module's card: its settings, or how to add it.
    ModuleButton(Module),
    /// The page a row's reason, or its card's condition, leads to.
    Link(RowId, Page),
    /// Keep on the status line while the taskbar's trial counts down.
    TrialKeep,
    /// An option of a row's segmented choice.
    Segment(RowId, usize),
    /// A switch or a checkbox.
    Toggle(RowId),
    /// An accent swatch; the last is Custom.
    Swatch(usize),
    /// A row's text field: the custom accent, or a thickness of its own.
    Field(RowId),
    /// A row's reset glyph.
    Reset(RowId),
    /// The info button of a row or a group heading, which opens its sheet.
    Info(super::sheet::SheetOwner),
    /// "Open" on a row's lock note: `config.ini` in the person's editor.
    LockOpen(RowId),
    /// The action ending a general row's note on the screens that keep their
    /// own value: the Screens page, the first such screen selected.
    GoToScreens(RowId),
    /// The band over the selected screen's rows, which answers nothing but
    /// keeps a click from the rows under it, and its action back to the map.
    Scope,
    ScopeChange,
    /// Content out of view that may hold a stop, not looked at yet: the focus
    /// waits before it.
    Unseen,
    Button(RowId),
    HotkeyChange(RowId),
    HotkeyClear(RowId),
    HotkeyTry,
    /// "Use it here instead" under a hotkey that another one holds.
    HotkeySwap(RowId),
    /// A line of the side panel's list, by its place, and a tool its focused
    /// line shows.
    BandRow(usize),
    BandTool(usize, super::band_tools::BandTool),
    BandAdd,
    /// A choice in a cascade of the list's "+ Add" menu; its rows that pick
    /// an app, file or folder for a quick command made behind the scenes;
    /// a row that opens a cascade; an icon row or a divider; a new quick
    /// command or routine.
    BandChoice(usize),
    BandPath(crate::ui::start::PathKind),
    BandCascade(super::band_model::BandCascade),
    BandInsert(super::band_tools::EmptyItem),
    BandNew(super::band_model::BandCascade),
    /// A line's action: a lock's line, a folder's Open.
    Line(RowId, usize),
    ConfirmYes(RowId),
    ConfirmNo(RowId),
    /// A search result.
    Result(usize),
    /// A row of the field's right-click menu, and its plate.
    TextMenuRow(usize),
    TextMenuPlate,
    /// The status line's action.
    StatusAction,
    /// The editor window's header action (Test run, Test, Bring forward),
    /// and its Done.
    HeaderAction,
    Done,
    Scrollbar,
    /// A screen of the map, by its place in the model, and an edge of it.
    MapScreen(usize),
    MapEdge(usize, DockEdge),
    Identify,
    /// An edge of the selected screen's cross.
    Edge(DockEdge),
    /// The status line's Keep and Revert while a change waits to be kept.
    GuardKeep,
    GuardRevert,
    /// The editors: a line of a list, a step's row (which opens or closes
    /// it), an open step's action, a kind chip of "Add a step" and of a
    /// step's "Add a step after", a template, a zone of a screen (both by
    /// place), "Where the app puts it", and a field's Browse.
    Choice(RowId, usize),
    StepRow(usize),
    StepAction(usize, super::editor::StepAction),
    KindChip(usize),
    AfterChip(usize),
    Template(usize),
    Zone(usize, usize),
    Unplace,
    Browse(RowId),
    /// A seed's slider, by its channel's place.
    SeedTrack(super::colours::Seed, usize),
    /// A colour offered for a row whose typed colour was refused: a
    /// suggestion, or the nearest readable.
    UseColour(RowId, crate::render::theme::Rgb8),
    /// A control of the colour history window, of the converter window, and
    /// of the modules history window.
    History(crate::ui::hexpick::HistoryTarget),
    /// A part of the quick ring's items, or of the sheet that adds one.
    Ring(super::ring_page::RingPart),
    Converter(crate::ui::converter::ConverterTarget),
    ModulesHistory(crate::ui::module_history::WindowTarget),
    /// A button about Hexway's own update, on About or under a version's notes.
    Update(crate::ui::update::UpdateAct),
}

impl Target {
    /// Whether the keyboard focus can rest on it.
    pub(in crate::ui) fn takes_focus(self) -> bool {
        !matches!(
            self,
            Target::Caption(_) | Target::Undo | Target::Redo | Target::Scrollbar | Target::Scope | Target::Unseen
        )
    }
}
