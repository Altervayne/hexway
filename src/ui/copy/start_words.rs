//! What Start's edits say, worded: the names Hexway gives a tile, a folder or
//! a routine with none of their own, a step's name in Start's history, and
//! the sentences Start's footer says after an edit, one after another.

// -- Crate Imports --
use super::Phrase;
use super::action_names::builtin_name;
use super::panel_words::{panel_label, panel_sentence, tab_name};
use super::side_words::{side_label, side_sentence};
use crate::config::{DefaultName, EditLabel, EditSaid, Footprint, ItemName, TileSize};
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};

const SEED_FILES: TextKey = TextKey::new("name.seed_files");
const UNNAMED_ROUTINE: TextKey = TextKey::new("name.unnamed_routine");
const UNNAMED_FOLDER: TextKey = TextKey::new("name.unnamed_folder");
const UNAVAILABLE: TextKey = TextKey::new("name.unavailable");
const DIVIDER: TextKey = TextKey::new("name.divider");
const ICON_ROW: TextKey = TextKey::new("name.icon_row");

const SIZE_SMALL: TextKey = TextKey::new("start.size_name.small");
const SIZE_MEDIUM: TextKey = TextKey::new("start.size_name.medium");
const SIZE_WIDE: TextKey = TextKey::new("start.size_name.wide");
const SIZE_LARGE: TextKey = TextKey::new("start.size_name.large");
const SIZE_CELLS: TemplateKey<2> = TemplateKey::new("start.size_name.cells", ["columns", "rows"]);

const MOVE: TemplateKey<1> = TemplateKey::new("start.edit.move", ["name"]);
const MOVE_INTO: TemplateKey<2> = TemplateKey::new("start.edit.move_into", ["name", "folder"]);
const MAKE_FOLDER: TemplateKey<2> =
    TemplateKey::new("start.edit.make_folder", ["target", "dragged"]);
const UNPIN: TemplateKey<1> = TemplateKey::new("start.edit.unpin", ["name"]);
const RESIZE: TemplateKey<2> = TemplateKey::new("start.edit.resize", ["name", "size"]);
const RENAME: TemplateKey<1> = TemplateKey::new("start.edit.rename", ["name"]);
const CHANGE_LOOK: TemplateKey<1> = TemplateKey::new("start.edit.change_look", ["name"]);
const RENAME_PAGE: TemplateKey<1> = TemplateKey::new("start.edit.rename_page", ["page"]);
const ADD_PAGE: TextKey = TextKey::new("start.edit.add_page");
const MOVE_PAGE: TemplateKey<2> = TemplateKey::new("start.edit.move_page", ["from", "to"]);
const PIN: TemplateKey<1> = TemplateKey::new("start.edit.pin", ["name"]);
const UPDATE_TILE: TemplateKey<1> = TemplateKey::new("start.edit.update_tile", ["app"]);
const REMOVE_EMPTY_PAGES: TextKey = TextKey::new("start.edit.remove_empty_pages");
const DELETE_PAGE: TemplateKey<1> = TemplateKey::new("start.edit.delete_page", ["page"]);
const FOLDER_FROM_TILES: PluralKey<0> = PluralKey::new("start.edit.folder_from_tiles", []);
const RESET: TextKey = TextKey::new("start.edit.reset");
const ADD_TO_SIDE: TemplateKey<1> = TemplateKey::new("start.edit.add_to_side", ["name"]);
const REMOVE_FROM_SIDE: TemplateKey<1> = TemplateKey::new("start.edit.remove_from_side", ["name"]);
const CHANGE_NAME_SHOWN: TextKey = TextKey::new("start.edit.change_name_shown");
const CHANGE_PICTURE_SHOWN: TextKey = TextKey::new("start.edit.change_picture_shown");

const ADDED_TO: TemplateKey<2> = TemplateKey::new("start.said.added_to", ["name", "folder"]);
const MADE_FOLDER_OF: TemplateKey<2> =
    TemplateKey::new("start.said.made_folder_of", ["target", "dragged"]);
const UNPINNED_FOLDER: PluralKey<1> = PluralKey::new("start.said.unpinned_folder", ["name"]);
const UNPINNED: TemplateKey<1> = TemplateKey::new("start.said.unpinned", ["name"]);
const PINNED_TO: TemplateKey<2> = TemplateKey::new("start.said.pinned_to", ["name", "page"]);
const LAUNCHERS_MOVED: TextKey = TextKey::new("start.said.launchers_moved");
const DELETED_PAGE: TemplateKey<1> = TemplateKey::new("start.said.deleted_page", ["page"]);
const MADE_FOLDER_FROM_TILES: PluralKey<0> =
    PluralKey::new("start.said.made_folder_from_tiles", []);
const MOVED_TO_PAGE: TemplateKey<2> =
    TemplateKey::new("start.said.moved_to_page", ["name", "page"]);
const MOVED_WITH_OTHERS: PluralKey<2> =
    PluralKey::new("start.said.moved_with_others", ["name", "page"]);
const START_RESET: TextKey = TextKey::new("start.said.reset");
const UNGROUPED: PluralKey<2> = PluralKey::new("start.said.ungrouped", ["name", "page"]);
const UNGROUP: TemplateKey<1> = TemplateKey::new("start.edit.ungroup", ["name"]);
const ADD_GROUP: TextKey = TextKey::new("start.edit.add_group");
const ADD_LABEL: TextKey = TextKey::new("start.edit.add_label");
const EDIT_LABEL: TemplateKey<1> = TemplateKey::new("start.edit.edit_label", ["name"]);
const EDIT_DIVIDER: TextKey = TextKey::new("start.edit.edit_divider");
const ALIGN: TemplateKey<1> = TemplateKey::new("start.edit.align", ["name"]);
const REMOVE_LABEL: TemplateKey<1> = TemplateKey::new("start.edit.remove_label", ["name"]);
const REMOVE_DIVIDER: TextKey = TextKey::new("start.edit.remove_divider");
const REMOVED_LABEL: TemplateKey<1> = TemplateKey::new("start.said.removed_label", ["name"]);
const REMOVED_DIVIDER: TextKey = TextKey::new("start.said.removed_divider");
const ADDED_TO_SIDE: TemplateKey<1> = TemplateKey::new("start.said.added_to_side", ["name"]);
const REMOVED_FROM_SIDE: TemplateKey<1> = TemplateKey::new("start.said.removed_from_side", ["name"]);
const NAME_CHANGED: TextKey = TextKey::new("start.said.name_changed");
const PICTURE_CHANGED: TextKey = TextKey::new("start.said.picture_changed");
const BACK_TO_NAME: TextKey = TextKey::new("start.said.back_to_name");
const BACK_TO_PICTURE: TextKey = TextKey::new("start.said.back_to_picture");
/// One sentence after another.
pub const SENTENCES: TemplateKey<2> = TemplateKey::new("common.sentences", ["first", "next"]);
/// Items of a list, one after another.
const LIST: TemplateKey<2> = TemplateKey::new("common.list", ["first", "next"]);

/// `items` as one list, in `catalog`'s language.
pub fn list_text(items: &[String], catalog: &Catalog) -> String {
    let mut items = items.iter();
    let first = items.next().cloned().unwrap_or_default();
    items.fold(first, |first, next| catalog.fill(LIST, [&first, next]))
}

/// The name Hexway words in `catalog`'s language.
pub fn default_name(name: &DefaultName, catalog: &Catalog) -> String {
    let key = match name {
        DefaultName::Builtin(token) => builtin_name(token).unwrap_or(UNAVAILABLE),
        DefaultName::SeedFiles => SEED_FILES,
        DefaultName::UnnamedRoutine => UNNAMED_ROUTINE,
        DefaultName::UnnamedFolder => UNNAMED_FOLDER,
        DefaultName::Unavailable => UNAVAILABLE,
        DefaultName::Divider => DIVIDER,
        DefaultName::IconRow => ICON_ROW,
        DefaultName::UnnamedTab(number) => return tab_name(*number, catalog),
    };
    catalog.text(key).to_owned()
}

/// A name as shown: its own, or the one Hexway words.
pub fn item_name(name: &ItemName, catalog: &Catalog) -> String {
    match name {
        ItemName::Own(own) => own.clone(),
        ItemName::Default(default) => default_name(default, catalog),
    }
}

/// A folder's name as shown: its own, or Hexway's for one with none.
pub fn folder_name(name: &str, catalog: &Catalog) -> String {
    if name.is_empty() {
        catalog.text(UNNAMED_FOLDER).to_owned()
    } else {
        name.to_owned()
    }
}

/// A routine's name as a phrase: its own, or Hexway's for one with none.
pub fn routine_phrase(name: &str) -> Phrase {
    if name.is_empty() {
        Phrase::new(UNNAMED_ROUTINE)
    } else {
        Phrase::verbatim(name)
    }
}

/// A routine's name as shown: its own, or Hexway's for one with none.
pub fn routine_name(name: &str, catalog: &Catalog) -> String {
    if name.is_empty() {
        catalog.text(UNNAMED_ROUTINE).to_owned()
    } else {
        name.to_owned()
    }
}

/// A size as a step names it: a tile size's name, or a footprint no size
/// has as its columns by its rows.
fn size_name(size: Footprint, catalog: &Catalog) -> String {
    let Some(size) = TileSize::of_footprint(size) else {
        return catalog.fill(SIZE_CELLS, [&size.columns.to_string(), &size.rows.to_string()]);
    };
    catalog
        .text(match size {
            TileSize::Small => SIZE_SMALL,
            TileSize::Medium => SIZE_MEDIUM,
            TileSize::Wide => SIZE_WIDE,
            TileSize::Large => SIZE_LARGE,
        })
        .to_owned()
}

/// A Start edit's name in its history.
pub fn edit_label(label: &EditLabel, catalog: &Catalog) -> String {
    let name = |name: &ItemName| item_name(name, catalog);
    match label {
        EditLabel::Move(item) => catalog.fill(MOVE, [&name(item)]),
        EditLabel::MoveInto { name: item, folder } => {
            catalog.fill(MOVE_INTO, [&name(item), &name(folder)])
        }
        EditLabel::MakeFolder { target, dragged } => {
            catalog.fill(MAKE_FOLDER, [&name(target), &name(dragged)])
        }
        EditLabel::Unpin(item) => catalog.fill(UNPIN, [&name(item)]),
        EditLabel::Resize { name: item, size } => {
            catalog.fill(RESIZE, [&name(item), &size_name(*size, catalog)])
        }
        EditLabel::Rename(item) => catalog.fill(RENAME, [&name(item)]),
        EditLabel::ChangeLook(item) => catalog.fill(CHANGE_LOOK, [&name(item)]),
        EditLabel::RenamePage(page) => catalog.fill(RENAME_PAGE, [&page.to_string()]),
        EditLabel::AddPage => catalog.text(ADD_PAGE).to_owned(),
        EditLabel::MovePage { from, to } => {
            catalog.fill(MOVE_PAGE, [&from.to_string(), &to.to_string()])
        }
        EditLabel::Pin(label) => catalog.fill(PIN, [label]),
        EditLabel::UpdateTile(app) => catalog.fill(UPDATE_TILE, [app]),
        EditLabel::RemoveEmptyPages => catalog.text(REMOVE_EMPTY_PAGES).to_owned(),
        EditLabel::DeletePage(page) => catalog.fill(DELETE_PAGE, [&page.to_string()]),
        EditLabel::FolderFromTiles(count) => catalog.count(FOLDER_FROM_TILES, *count, []),
        EditLabel::Ungroup(item) => catalog.fill(UNGROUP, [&name(item)]),
        EditLabel::AddGroup => catalog.text(ADD_GROUP).to_owned(),
        EditLabel::AddLabel => catalog.text(ADD_LABEL).to_owned(),
        EditLabel::EditText(ItemName::Default(DefaultName::Divider)) => catalog.text(EDIT_DIVIDER).to_owned(),
        EditLabel::EditText(item) => catalog.fill(EDIT_LABEL, [&name(item)]),
        EditLabel::Align(item) => catalog.fill(ALIGN, [&name(item)]),
        EditLabel::RemoveLabel(item) => catalog.fill(REMOVE_LABEL, [&name(item)]),
        EditLabel::RemoveDivider => catalog.text(REMOVE_DIVIDER).to_owned(),
        EditLabel::Reset => catalog.text(RESET).to_owned(),
        EditLabel::AddToSide(item) => catalog.fill(ADD_TO_SIDE, [&name(item)]),
        EditLabel::RemoveFromSide(item) => catalog.fill(REMOVE_FROM_SIDE, [&name(item)]),
        EditLabel::ChangeNameShown => catalog.text(CHANGE_NAME_SHOWN).to_owned(),
        EditLabel::ChangePictureShown => catalog.text(CHANGE_PICTURE_SHOWN).to_owned(),
        EditLabel::AddPanel
        | EditLabel::RemovePanel
        | EditLabel::AddTab
        | EditLabel::RenameTab(_)
        | EditLabel::MoveTab(_)
        | EditLabel::RemoveTab(_) => panel_label(label, catalog),
        EditLabel::MoveInSide(_)
        | EditLabel::AddIconRow
        | EditLabel::AddSideDivider
        | EditLabel::RemoveIconRow
        | EditLabel::ShowAsIcon(_)
        | EditLabel::ShowWithName(_)
        | EditLabel::PanelSide => side_label(label, catalog),
    }
}

/// One sentence an edit says.
fn edit_sentence(said: &EditSaid, catalog: &Catalog) -> String {
    let name = |name: &ItemName| item_name(name, catalog);
    match said {
        EditSaid::AddedTo { name: item, folder } => {
            catalog.fill(ADDED_TO, [&name(item), &name(folder)])
        }
        EditSaid::MadeFolderOf { target, dragged } => {
            catalog.fill(MADE_FOLDER_OF, [&name(target), &name(dragged)])
        }
        EditSaid::UnpinnedFolder { name: item, apps } => {
            catalog.count(UNPINNED_FOLDER, *apps, [&name(item)])
        }
        EditSaid::Unpinned(item) => catalog.fill(UNPINNED, [&name(item)]),
        EditSaid::PinnedTo { label, page } => catalog.fill(PINNED_TO, [label, &page.to_string()]),
        EditSaid::LaunchersMovedToFirstPage => catalog.text(LAUNCHERS_MOVED).to_owned(),
        EditSaid::DeletedPage(page) => catalog.fill(DELETED_PAGE, [&page.to_string()]),
        EditSaid::MadeFolderFromTiles(count) => catalog.count(MADE_FOLDER_FROM_TILES, *count, []),
        EditSaid::MovedToPage {
            name: item,
            others: 0,
            page,
        } => catalog.fill(MOVED_TO_PAGE, [&name(item), &page.to_string()]),
        EditSaid::MovedToPage {
            name: item,
            others,
            page,
        } => catalog.count(MOVED_WITH_OTHERS, *others, [&name(item), &page.to_string()]),
        EditSaid::StartReset => catalog.text(START_RESET).to_owned(),
        EditSaid::RemovedLabel(item) => catalog.fill(REMOVED_LABEL, [&name(item)]),
        EditSaid::RemovedDivider => catalog.text(REMOVED_DIVIDER).to_owned(),
        EditSaid::Ungrouped { name: item, count, page } => {
            catalog.count(UNGROUPED, *count, [&name(item), &page.to_string()])
        }
        EditSaid::AddedToSide(item) => catalog.fill(ADDED_TO_SIDE, [&name(item)]),
        EditSaid::RemovedFromSide(item) => catalog.fill(REMOVED_FROM_SIDE, [&name(item)]),
        EditSaid::NameChanged => catalog.text(NAME_CHANGED).to_owned(),
        EditSaid::PictureChanged => catalog.text(PICTURE_CHANGED).to_owned(),
        EditSaid::BackToWindowsName => catalog.text(BACK_TO_NAME).to_owned(),
        EditSaid::BackToWindowsPicture => catalog.text(BACK_TO_PICTURE).to_owned(),
        EditSaid::RemovedTab { .. } | EditSaid::RemovedPanel { .. } => panel_sentence(said, catalog),
        EditSaid::RemovedIconRow(_) => side_sentence(said, catalog),
    }
}

/// What an edit says, its sentences one after another; `None` when it says
/// nothing.
pub fn edit_said(said: &[EditSaid], catalog: &Catalog) -> Option<String> {
    said.iter()
        .map(|said| edit_sentence(said, catalog))
        .reduce(|first, next| catalog.fill(SENTENCES, [&first, &next]))
}
