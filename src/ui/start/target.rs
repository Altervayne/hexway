//! What in Start can be hovered, pressed or focused: every control the
//! pointer hits and the keyboard moves between, by what it is and, for a
//! repeated one, its index.

/// What can be hovered, pressed or focused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// A tile, a group, or in edit mode a label, by its index on the page.
    Tile(usize),
    /// A label out of edit mode: no hover, no press, no focus; only its menu.
    Label(usize),
    Chip(usize),
    /// The band's "+N" chip, which opens the chips with no room as a menu.
    ChipMore,
    /// Edit mode: a chip's remove glyph, by the chip's place, and the "+"
    /// chip after the last.
    ChipRemove(usize),
    ChipAdd,
    /// Edit mode's "+ Add" tile at the end of the page.
    AddTile,
    PageDot(usize),
    /// The person in the footer: the avatar and the name, one control.
    Account,
    Gear,
    Power,
    MenuRow(usize),
    ConfirmYes,
    ConfirmNo,
    Row(usize),
    /// The header's pencil, and its "All apps" button.
    EditButton,
    AllAppsButton,
    /// All apps: "< Pinned", the letters button, a letter, an app's row.
    PinnedButton,
    LettersButton,
    Letter(char),
    AppRow(usize),
    /// Edit mode: a tile's remove button and its size handle.
    RemoveBadge(usize),
    ResizeHandle(usize),
    /// Edit mode's toolbar.
    PageName,
    AddPage,
    Undo,
    Redo,
    More,
    Done,
    /// The open folder: a tile in it, its name, the dimmed page around it.
    FolderItem(usize),
    FolderName,
    Scrim,
    /// A context menu's row, and its plate.
    ContextRow(usize),
    ContextPlate,
    /// The footer line's chip: Undo, or Redo after an undo.
    FooterChip,
    /// The footer's "Make a group" while tiles are picked.
    MakeGroup,
    /// Retry, after a save failed.
    RetrySave,
    /// The empty page's two buttons.
    EmptyAllApps,
    EmptyEdit,
    /// The grid's empty space.
    Grid,
    /// The name field a rename types into.
    NameField,
    /// The query's text in the search row, while it holds some.
    Query,
    /// An overlay's plate (a folder's panel, the letter grid), which takes a
    /// click without closing.
    Plate,
    /// The ask before a run: Run (once, or all), Trust, Cancel.
    AskRun,
    AskTrust,
    AskCancel,
    /// A control of the image picker.
    Picker(super::picker::PickerHit),
}
