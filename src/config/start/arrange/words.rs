//! What a Start edit says about itself, as values: the step's name in Start's
//! history and the sentences Start's footer says after it. Start words them
//! in the language active then; nothing here is ever written to a file.

// -- Crate Imports --
use crate::config::settings::StepLabel;
use crate::config::start::default_name::ItemName;
use crate::config::start::footprint::Footprint;

/// A Start edit, as its history names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditLabel {
    Move(ItemName),
    MoveInto {
        name: ItemName,
        folder: ItemName,
    },
    MakeFolder {
        target: ItemName,
        dragged: ItemName,
    },
    Unpin(ItemName),
    /// To a tile's size, or to a group's or a label's footprint.
    Resize {
        name: ItemName,
        size: Footprint,
    },
    Rename(ItemName),
    ChangeLook(ItemName),
    /// Pages count from 1.
    RenamePage(usize),
    AddPage,
    MovePage {
        from: usize,
        to: usize,
    },
    Pin(String),
    /// A tile pointed at the app its program is listed under now: that
    /// app's name.
    UpdateTile(String),
    RemoveEmptyPages,
    DeletePage(usize),
    /// How many tiles went into the folder.
    FolderFromTiles(usize),
    Ungroup(ItemName),
    AddGroup,
    AddLabel,
    /// A label's text changed: its text before.
    EditText(ItemName),
    /// A label's alignment changed.
    Align(ItemName),
    /// A label taken off its page, and one that held no text.
    RemoveLabel(ItemName),
    RemoveDivider,
    /// A tab panel made, and one taken apart.
    AddPanel,
    RemovePanel,
    /// A tab made, renamed (by its name before), moved, or taken apart.
    AddTab,
    RenameTab(ItemName),
    MoveTab(ItemName),
    RemoveTab(ItemName),
    Reset,
    /// An item put on the side panel, and one taken off it.
    AddToSide(ItemName),
    RemoveFromSide(ItemName),
    /// An item or an icon moved in the side panel.
    MoveInSide(ItemName),
    /// An icon row or a divider put on the side panel, and an icon row taken
    /// off it.
    AddIconRow,
    AddSideDivider,
    RemoveIconRow,
    /// An action shown as an icon, and an icon shown with its name.
    ShowAsIcon(ItemName),
    ShowWithName(ItemName),
    /// The side panel put on the other side of Start.
    PanelSide,
    /// The name or the picture Start shows for the person: never a name.
    ChangeNameShown,
    ChangePictureShown,
}

/// One sentence Start's footer says after an edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditSaid {
    AddedTo {
        name: ItemName,
        folder: ItemName,
    },
    MadeFolderOf {
        target: ItemName,
        dragged: ItemName,
    },
    UnpinnedFolder {
        name: ItemName,
        apps: usize,
    },
    Unpinned(ItemName),
    /// Pages count from 1.
    PinnedTo {
        label: String,
        page: usize,
    },
    LaunchersMovedToFirstPage,
    DeletedPage(usize),
    MadeFolderFromTiles(usize),
    /// A group taken apart: how many tiles went back, on which page (from 1).
    Ungrouped {
        name: ItemName,
        count: usize,
        page: usize,
    },
    /// Tiles a full page pushed on: the first, how many more, the page.
    MovedToPage {
        name: ItemName,
        others: usize,
        page: usize,
    },
    StartReset,
    /// A label taken off its page, and one that held no text.
    RemovedLabel(ItemName),
    RemovedDivider,
    /// A tab taken apart: how many items went back, on which page (from 1).
    RemovedTab {
        name: ItemName,
        count: usize,
        page: usize,
    },
    /// A tab panel taken apart: how many items went back, on which pages
    /// (from 1, in order).
    RemovedPanel {
        count: usize,
        pages: Vec<usize>,
    },
    AddedToSide(ItemName),
    RemovedFromSide(ItemName),
    /// An icon row taken off the side panel, with how many icons went back
    /// in it as actions.
    RemovedIconRow(usize),
    /// The name or picture Start shows changed, or went back to the Windows
    /// account's.
    NameChanged,
    PictureChanged,
    BackToWindowsName,
    BackToWindowsPicture,
}

impl StepLabel for EditLabel {
    fn text_length(&self) -> usize {
        let names: usize = match self {
            EditLabel::Move(name)
            | EditLabel::Unpin(name)
            | EditLabel::Rename(name)
            | EditLabel::ChangeLook(name)
            | EditLabel::Resize { name, .. }
            | EditLabel::Ungroup(name)
            | EditLabel::EditText(name)
            | EditLabel::Align(name)
            | EditLabel::RemoveLabel(name)
            | EditLabel::RenameTab(name)
            | EditLabel::MoveTab(name)
            | EditLabel::RemoveTab(name)
            | EditLabel::AddToSide(name)
            | EditLabel::RemoveFromSide(name)
            | EditLabel::MoveInSide(name)
            | EditLabel::ShowAsIcon(name)
            | EditLabel::ShowWithName(name) => name.weight(),
            EditLabel::MoveInto { name, folder } => name.weight() + folder.weight(),
            EditLabel::MakeFolder { target, dragged } => target.weight() + dragged.weight(),
            EditLabel::Pin(label) | EditLabel::UpdateTile(label) => label.len(),
            EditLabel::RenamePage(_)
            | EditLabel::AddPage
            | EditLabel::MovePage { .. }
            | EditLabel::RemoveEmptyPages
            | EditLabel::DeletePage(_)
            | EditLabel::FolderFromTiles(_)
            | EditLabel::Reset
            | EditLabel::AddGroup
            | EditLabel::AddLabel
            | EditLabel::AddPanel
            | EditLabel::RemovePanel
            | EditLabel::AddTab
            | EditLabel::RemoveDivider
            | EditLabel::AddIconRow
            | EditLabel::AddSideDivider
            | EditLabel::RemoveIconRow
            | EditLabel::PanelSide
            | EditLabel::ChangeNameShown
            | EditLabel::ChangePictureShown => 0,
        };
        names + std::mem::size_of::<EditLabel>()
    }
}
