//! The edits Start makes to its layout, each naming what it touches by the
//! place Start shows it in, and why one is refused.

// -- Crate Imports --
use super::address::{ItemAddress, PageAddress, TabAddress};
use crate::config::start::app_icon::AppIconTarget;
use crate::config::start::appearance::{IconShape, TileAppearance, TileIcon};
use crate::config::start::footprint::Footprint;
use crate::config::start::grid::Anchor;
use crate::config::start::label::LabelAlign;
use crate::config::start::target::TileTarget;

/// One edit to Start's layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutEdit {
    /// To `cell` (its column, then its row) of `page`, pushing the tiles it
    /// covers to the nearest free cells, or to the first free cell; a page
    /// past the last is made for it.
    Place {
        item: ItemAddress,
        page: usize,
        cell: Option<Anchor>,
    },
    /// Into a tab: to `cell` of the tab's grid, pushing what it covers, or
    /// to its first free cell; refused when the tab has no room.
    PlaceInTab {
        item: ItemAddress,
        tab: TabAddress,
        cell: Option<Anchor>,
    },
    /// Into a folder, at `index` among its shown tiles or at its end.
    MoveIntoFolder {
        item: ItemAddress,
        folder: ItemAddress,
        index: Option<usize>,
    },
    /// A folder of `target` and `dragged`, in the target's place.
    MakeFolder {
        target: ItemAddress,
        dragged: ItemAddress,
    },
    /// A folder of every listed page tile, in the first one's place.
    FolderFromSelection {
        items: Vec<ItemAddress>,
    },
    /// A group taken apart: its tiles back on its page.
    Ungroup {
        item: ItemAddress,
    },
    /// An empty group of medium size on `page`: at the free place nearest
    /// `cell` when one is given, else at the first free one; on the next
    /// page with room when this one has none.
    AddGroup {
        page: usize,
        cell: Option<Anchor>,
    },
    /// A label holding `text`, four cells by one, landing as a new group
    /// does.
    AddLabel {
        page: usize,
        cell: Option<Anchor>,
        text: String,
    },
    /// A tab panel of the default size with one tab, landing as a new group
    /// does.
    AddPanel {
        page: usize,
        cell: Option<Anchor>,
    },
    /// A new last tab in a panel.
    AddTab {
        panel: ItemAddress,
    },
    /// An empty name goes back to the one Hexway words.
    RenameTab {
        tab: TabAddress,
        name: String,
    },
    /// To place `to` among its panel's tabs.
    MoveTab {
        tab: TabAddress,
        to: usize,
    },
    /// A tab taken apart, its items back on its page; the only tab of a
    /// panel takes the panel with it.
    RemoveTab {
        tab: TabAddress,
    },
    /// Where a label's text sits across its cells.
    AlignLabel {
        item: ItemAddress,
        align: LabelAlign,
    },
    /// A group, a label or a tab panel across the whole grid, its rows kept,
    /// from the first column.
    FullWidth {
        item: ItemAddress,
    },
    /// Unpin a tile, or a folder with its tiles; take a label off, or a tab
    /// panel apart, its items back on its page.
    Remove {
        item: ItemAddress,
    },
    /// A tile to a footprint one of its four sizes has; a group, a label or
    /// a tab panel to any footprint, held inside its bounds, a panel never
    /// smaller than its tabs hold.
    Resize {
        item: ItemAddress,
        size: Footprint,
    },
    /// An empty name goes back to the default one; a label keeps its text
    /// when the new one is empty.
    RenameItem {
        item: ItemAddress,
        name: String,
    },
    RenamePage {
        page: PageAddress,
        name: String,
    },
    /// A tile's icon, picture or plate.
    SetAppearance {
        item: ItemAddress,
        appearance: TileAppearance,
    },
    AddPage,
    DeletePage {
        page: PageAddress,
    },
    MovePage {
        from: PageAddress,
        to: usize,
    },
    /// Pin an app on `page` at the free place nearest `cell`, or at its
    /// first free cell; on the next page with room when it has none.
    Pin {
        target: TileTarget,
        target_path: Option<String>,
        label: String,
        page: usize,
        cell: Option<Anchor>,
    },
    /// Remove every empty, unnamed page but `keep`, leaving at least one.
    DropEmptyPages {
        keep: Option<usize>,
    },
    /// Remove every record of a layout class: the seed shows again.
    Reset,
    /// The icon Hexway shows for an app everywhere, or its own again with
    /// `None`; `name` is the app's, for the step's words.
    SetAppIcon {
        target: AppIconTarget,
        icon: Option<(TileIcon, IconShape)>,
        name: String,
    },
}

/// Why an edit was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangeRefusal {
    /// What it names is no longer where it was shown.
    Stale,
    /// It would change nothing.
    NothingChanged,
    /// A `config.ini` launcher's tile cannot be unpinned or renamed.
    Locked,
    /// The last page cannot be deleted.
    LastPage,
    /// The edit does not apply to what it names.
    NotAllowed,
    /// The page has no room for what it would push aside.
    NoRoom,
    /// A deleted page's `config.ini` tile would have no room but on a page
    /// made again for it.
    LauncherNoRoom,
    /// A tab panel cannot be smaller than what its tabs hold.
    TooSmall,
}
