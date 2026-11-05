//! What in Start can be hovered, pressed or focused: every control the
//! pointer hits and the keyboard moves between, by what it is and, for a
//! repeated one, its index.

// -- Crate Imports --
use super::drag::Spot;

/// What can be hovered, pressed or focused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// A tile, a group, a tab panel (its strip's empty end and its well), or
    /// in edit mode a label, by its index on the page.
    Tile(usize),
    /// A tab panel's parts, by the panel's index on the page: a tab's pill
    /// by the tab's place, "More tabs", "+", and in edit mode its grip.
    Pill(usize, usize),
    MoreTabs(usize),
    AddTab(usize),
    Grip(usize),
    /// An item of the tab a panel shows, by the panel's index and the
    /// item's place in the tab; and in edit mode its remove button and its
    /// size handle.
    Inner(usize, usize),
    InnerRemove(usize, usize),
    InnerHandle(usize, usize),
    /// A label out of edit mode: no hover, no press, no focus; only its menu.
    Label(usize),
    /// The side panel: an item, by its place in the list (in edit mode an
    /// icon row with no icons and a divider too); an icon, by its row's
    /// place and its own in the row; and "+N", which opens the items with
    /// no room as a menu.
    SideItem(usize),
    SideIcon(usize, usize),
    SideMore,
    /// The side panel's own space, for its menu; edit mode's "+ Add" on its
    /// foot line, and the remove buttons of an item and of an icon.
    SidePanel,
    SideAdd,
    SideRemove(usize),
    SideIconRemove(usize, usize),
    /// Edit mode's "+ Add" tile at the end of the page.
    AddTile,
    PageDot(usize),
    /// The person at the side panel's head: the avatar and the name, one
    /// control.
    Account,
    Gear,
    Power,
    MenuRow(usize),
    ConfirmYes,
    ConfirmNo,
    Row(usize),
    /// An answer card's "Open in converter", by the card's line.
    OpenInConverter(usize),
    /// The header's pencil, and its "All apps" button.
    EditButton,
    AllAppsButton,
    /// All apps: "< Pinned", the letters button, a letter, an app's row.
    PinnedButton,
    LettersButton,
    Letter(char),
    AppRow(usize),
    /// Edit mode: a tile's remove button and its size handle, and the mark
    /// on an item this screen shows away from home.
    RemoveBadge(usize),
    ResizeHandle(usize),
    Visiting(usize),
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
    /// A context menu's row, its plate, and a row of the cascade beside it.
    ContextRow(usize),
    ContextPlate,
    CascadeRow(usize),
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

impl Target {
    /// Whether a click of `button` on it counts: any primary one, a secondary
    /// or middle one where `has_menu` says, and a secondary one on a menu's
    /// row, which opens a jump list item's own choices.
    pub(super) fn takes(self, button: super::StartButton) -> bool {
        let on_menu_row = matches!(self, Target::ContextRow(_) | Target::CascadeRow(_));
        button == super::StartButton::Primary || self.has_menu() || (button == super::StartButton::Secondary && on_menu_row)
    }

    /// Whether a secondary or middle click on it counts: it has a menu of
    /// its own, or a middle click opens it.
    pub(super) fn has_menu(self) -> bool {
        matches!(
            self,
            Target::Tile(_)
                | Target::Label(_)
                | Target::AppRow(_)
                | Target::Row(_)
                | Target::FolderItem(_)
                | Target::Pill(..)
                | Target::Inner(..)
                | Target::Account
                | Target::NameField
                | Target::Query
                | Target::SideItem(_)
                | Target::SideIcon(..)
                | Target::SidePanel
                | Target::Gear
                | Target::Power
        )
    }

    /// The item a tile's or a tab item's target names.
    pub(super) fn spot(self) -> Option<Spot> {
        match self {
            Target::Tile(index) => Some(Spot::page(index)),
            Target::Inner(index, inner) => Some(Spot {
                index,
                inner: Some(inner),
            }),
            _ => None,
        }
    }
}

impl Spot {
    /// The target of the item it names.
    pub(super) fn target(self) -> Target {
        match self.inner {
            Some(inner) => Target::Inner(self.index, inner),
            None => Target::Tile(self.index),
        }
    }
}
