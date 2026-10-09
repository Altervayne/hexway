//! What the pointer or the keyboard can land on in the settings window. Each
//! frame records where every target sits, so a click hits what was drawn.

// -- Crate Imports --
use super::outcome::CaptionCommand;
use super::pages::Page;
use super::rows::RowId;

/// A part of the settings window that answers input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Target {
    Caption(CaptionCommand),
    Undo,
    Redo,
    Search,
    Nav(Page),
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
    /// "Open" on a row's lock note: `config.ini` in the person's editor.
    LockOpen(RowId),
    Button(RowId),
    HotkeyChange(RowId),
    HotkeyClear(RowId),
    HotkeyTry,
    /// "Use it here instead" under a hotkey that another one holds.
    HotkeySwap(RowId),
    /// A chip of the band list, and its remove glyph.
    BandRow(usize),
    BandRemove(usize),
    BandAdd,
    /// A choice in the band's "+ Add" menu.
    BandChoice(usize),
    /// A line's action: a lock's line, a folder's Open.
    Line(RowId, usize),
    ConfirmYes(RowId),
    ConfirmNo(RowId),
    /// A search result.
    Result(usize),
    /// The status line's action.
    StatusAction,
    Scrollbar,
}

impl Target {
    /// Whether the keyboard focus can rest on it.
    pub(in crate::ui) fn takes_focus(self) -> bool {
        !matches!(
            self,
            Target::Caption(_) | Target::Undo | Target::Redo | Target::Scrollbar
        )
    }
}
