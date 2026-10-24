//! The side panel's list edited as Start shows it. Start leaves off what it
//! cannot show (an entry this build cannot read, a quick command gone), so an
//! edit names items by their places among those shown, and icons by theirs
//! among a row's shown icons; it is made on the list `settings.ini` holds
//! now, where what Start leaves off keeps its place. Removing an icon row
//! puts its icons back as actions where it was; a move that empties a row
//! takes the row with it. An edit stops at 32 items and 5 icons a row, and
//! an entry shows once anywhere in the panel: an edit that would show one a
//! second time, as an action or an icon, is refused. Taking off an icon row
//! never grows the panel past 32 items (or past what a longer list read
//! from the file held): when its icons would, it is refused as full, and
//! they can go one by one.

// -- Crate Imports --
use super::side_edits::SideRefusal;
use super::side_places::{entry_point, insert_point, stored_entry, stored_item};
use crate::config::look::{BandEntry, ICON_ROW_CAP, SIDE_ITEMS_CAP, SideItem};

/// One change to the side panel, by the places Start shows: `index` and
/// `from` name an item among those shown, `entry` an icon among its row's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideEdit {
    /// `item` before the shown item `at`, or at the end past them.
    Insert { at: usize, item: SideItem },
    /// `entry` into the icon row `row`, before its icon `position`.
    InsertIcon { row: usize, position: usize, entry: BandEntry },
    /// An item taken off; an icon row's icons stay as actions in its place.
    Remove { index: usize },
    /// One icon taken out of its row.
    RemoveIcon { index: usize, entry: usize },
    /// An item to the place `to` among those shown once it has left its own.
    Move { from: usize, to: usize },
    /// An icon to the place `to` in its row once it has left its own.
    MoveIcon { index: usize, from: usize, to: usize },
    /// An icon out of its row, as an action before the shown item `at`.
    IconOut { index: usize, entry: usize, at: usize },
    /// An action into the icon row `row`, before its icon `position`.
    IntoRow { from: usize, row: usize, position: usize },
    /// An icon into another icon row, before its icon `position`.
    IconAcross { index: usize, entry: usize, row: usize, position: usize },
    /// An action shown as an icon: at the end of the row above it when that
    /// row has room, else as a row of its own in its place.
    ShowAsIcon { index: usize },
    /// An icon shown with its name, as an action just after its row.
    ShowWithName { index: usize, entry: usize },
}

/// What an edit did, for the step it makes and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideDone {
    Added(BandEntry),
    AddedRow,
    AddedDivider,
    Removed(BandEntry),
    /// An icon row taken off, with how many of its icons Start showed.
    RemovedRow(usize),
    RemovedDivider,
    /// An action or an icon moved; `None` for an icon row or a divider.
    Moved(Option<BandEntry>),
    MovedRow,
    AsIcon(BandEntry),
    WithName(BandEntry),
}

/// The list an edit makes, and what it did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideEdited {
    pub items: Vec<SideItem>,
    pub done: SideDone,
}

/// The entries of the icon row written at `at`.
fn row_at(items: &mut [SideItem], at: usize) -> Result<&mut Vec<BandEntry>, SideRefusal> {
    match items.get_mut(at) {
        Some(SideItem::Icons(entries)) => Ok(entries),
        _ => Err(SideRefusal::Unchanged),
    }
}

/// `entry` into the row `entries`, refused when the row is full or holds it.
fn put_in_row(entries: &mut Vec<BandEntry>, at: usize, entry: BandEntry) -> Result<(), SideRefusal> {
    if entries.contains(&entry) {
        return Err(SideRefusal::Held);
    }
    if entries.len() >= ICON_ROW_CAP {
        return Err(SideRefusal::RowFull);
    }
    entries.insert(at.min(entries.len()), entry);
    Ok(())
}

/// Refused as held when `entry` shows in `list` in any item but the one
/// written at `except`.
fn once(list: &[SideItem], except: Option<usize>, entry: &BandEntry) -> Result<(), SideRefusal> {
    let elsewhere = list.iter().enumerate().any(|(at, item)| Some(at) != except && item.entries().contains(entry));
    match elsewhere {
        true => Err(SideRefusal::Held),
        false => Ok(()),
    }
}

/// The list `edit` makes of `items`, whose entries Start shows as `shows`
/// says, and what it did; refused when it changes nothing, or would make the
/// panel or a row longer than an edit makes it.
pub fn apply_side_edit(
    items: &[SideItem],
    shows: &dyn Fn(&BandEntry) -> bool,
    edit: &SideEdit,
) -> Result<SideEdited, SideRefusal> {
    let mut list = items.to_vec();
    let found = |list: &[SideItem], place: usize| stored_item(list, shows, place).ok_or(SideRefusal::Unchanged);
    let full = |list: &[SideItem]| match list.len() >= SIDE_ITEMS_CAP {
        true => Err(SideRefusal::PanelFull),
        false => Ok(()),
    };
    let done = match edit.clone() {
        SideEdit::Insert { at, item } => {
            full(&list)?;
            item.entries().iter().try_for_each(|entry| once(&list, None, entry))?;
            let point = insert_point(&list, shows, at);
            list.insert(point, item.clone());
            match item {
                SideItem::Action(entry) => SideDone::Added(entry),
                SideItem::Icons(_) => SideDone::AddedRow,
                SideItem::Divider => SideDone::AddedDivider,
                SideItem::Unreadable(_) => return Err(SideRefusal::Unchanged),
            }
        }
        SideEdit::InsertIcon { row, position, entry } => {
            let stored = found(&list, row)?;
            once(&list, Some(stored), &entry)?;
            let entries = row_at(&mut list, stored)?;
            let point = entry_point(entries, shows, position);
            put_in_row(entries, point, entry.clone())?;
            SideDone::Added(entry)
        }
        SideEdit::Remove { index } => {
            let stored = found(&list, index)?;
            match list.remove(stored) {
                SideItem::Action(entry) => SideDone::Removed(entry),
                SideItem::Icons(entries) => {
                    entries.iter().try_for_each(|entry| once(&list, None, entry))?;
                    if list.len() + entries.len() > SIDE_ITEMS_CAP.max(items.len()) {
                        return Err(SideRefusal::PanelFull);
                    }
                    let count = entries.iter().filter(|entry| shows(entry)).count();
                    let actions = entries.into_iter().map(SideItem::Action);
                    list.splice(stored..stored, actions);
                    SideDone::RemovedRow(count)
                }
                SideItem::Divider | SideItem::Unreadable(_) => SideDone::RemovedDivider,
            }
        }
        SideEdit::RemoveIcon { index, entry } => {
            let stored = found(&list, index)?;
            let row = row_at(&mut list, stored)?;
            let at = stored_entry(row, shows, entry).ok_or(SideRefusal::Unchanged)?;
            let removed = row.remove(at);
            if row.is_empty() {
                list.remove(stored);
            }
            SideDone::Removed(removed)
        }
        SideEdit::Move { from, to } => {
            let stored = found(&list, from)?;
            let item = list.remove(stored);
            let point = insert_point(&list, shows, to);
            list.insert(point, item.clone());
            match item {
                SideItem::Action(entry) => SideDone::Moved(Some(entry)),
                SideItem::Icons(_) => SideDone::MovedRow,
                _ => SideDone::Moved(None),
            }
        }
        SideEdit::MoveIcon { index, from, to } => {
            let stored = found(&list, index)?;
            let row = row_at(&mut list, stored)?;
            let at = stored_entry(row, shows, from).ok_or(SideRefusal::Unchanged)?;
            let moved = row.remove(at);
            let point = entry_point(row, shows, to);
            row.insert(point, moved.clone());
            SideDone::Moved(Some(moved))
        }
        SideEdit::IconOut { index, entry, at } => {
            let stored = found(&list, index)?;
            let mut point = insert_point(&list, shows, at);
            let row = row_at(&mut list, stored)?;
            let held = stored_entry(row, shows, entry).ok_or(SideRefusal::Unchanged)?;
            let (empties, taken) = (row.len() == 1, row[held].clone());
            once(&list, Some(stored), &taken)?;
            if !empties {
                full(&list)?;
            }
            let row = row_at(&mut list, stored)?;
            let moved = row.remove(held);
            if empties {
                list.remove(stored);
                point -= usize::from(stored < point);
            }
            list.insert(point, SideItem::Action(moved.clone()));
            SideDone::Moved(Some(moved))
        }
        SideEdit::IntoRow { from, row, position } => {
            let stored = found(&list, from)?;
            let into = found(&list, row)?;
            let SideItem::Action(entry) = list[stored].clone() else {
                return Err(SideRefusal::Unchanged);
            };
            let entries = row_at(&mut list, into)?;
            let point = entry_point(entries, shows, position);
            put_in_row(entries, point, entry.clone())?;
            list.remove(stored);
            SideDone::Moved(Some(entry))
        }
        SideEdit::IconAcross { index, entry, row, position } if index == row => {
            let to = position.saturating_sub(usize::from(position > entry));
            let edit = SideEdit::MoveIcon { index, from: entry, to };
            return apply_side_edit(items, shows, &edit);
        }
        SideEdit::IconAcross { index, entry, row, position } => {
            let stored = found(&list, index)?;
            let into = found(&list, row)?;
            let source = row_at(&mut list, stored)?;
            let held = stored_entry(source, shows, entry).ok_or(SideRefusal::Unchanged)?;
            let moved = source.remove(held);
            let empties = source.is_empty();
            let target = row_at(&mut list, into)?;
            let point = entry_point(target, shows, position);
            put_in_row(target, point, moved.clone())?;
            if empties {
                list.remove(stored);
            }
            SideDone::Moved(Some(moved))
        }
        SideEdit::ShowAsIcon { index } => {
            let stored = found(&list, index)?;
            let SideItem::Action(entry) = list[stored].clone() else {
                return Err(SideRefusal::Unchanged);
            };
            let above = index.checked_sub(1).and_then(|place| stored_item(&list, shows, place));
            let joins = above.is_some_and(|above| match &list[above] {
                SideItem::Icons(entries) => entries.len() < ICON_ROW_CAP && !entries.contains(&entry),
                _ => false,
            });
            match above.filter(|_| joins) {
                Some(above) => {
                    row_at(&mut list, above)?.push(entry.clone());
                    list.remove(stored);
                }
                None => list[stored] = SideItem::Icons(vec![entry.clone()]),
            }
            SideDone::AsIcon(entry)
        }
        SideEdit::ShowWithName { index, entry } => {
            let stored = found(&list, index)?;
            let row = row_at(&mut list, stored)?;
            let held = stored_entry(row, shows, entry).ok_or(SideRefusal::Unchanged)?;
            let (empties, taken) = (row.len() == 1, row[held].clone());
            once(&list, Some(stored), &taken)?;
            if !empties {
                full(&list)?;
            }
            let row = row_at(&mut list, stored)?;
            let moved = row.remove(held);
            list.insert(stored + 1, SideItem::Action(moved.clone()));
            if empties {
                list.remove(stored);
            }
            SideDone::WithName(moved)
        }
    };
    if list == items {
        return Err(SideRefusal::Unchanged);
    }
    Ok(SideEdited { items: list, done })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SideDone, SideEdit, apply_side_edit};
    use crate::config::look::{BandEntry, SideItem};
    use crate::config::start::SideRefusal;

    fn builtin(token: &str) -> BandEntry {
        BandEntry::Builtin(token.to_owned())
    }

    fn action(token: &str) -> SideItem {
        SideItem::Action(builtin(token))
    }

    fn row(tokens: &[&str]) -> SideItem {
        SideItem::Icons(tokens.iter().map(|token| builtin(token)).collect())
    }

    /// Start shows every entry but one naming "gone".
    fn shows(entry: &BandEntry) -> bool {
        *entry != builtin("gone")
    }

    fn edited(items: &[SideItem], edit: SideEdit) -> Result<Vec<SideItem>, SideRefusal> {
        apply_side_edit(items, &shows, &edit).map(|edited| edited.items)
    }

    /// The scene's panel: a full icon row, a divider, then places and tools.
    fn panel() -> Vec<SideItem> {
        vec![
            row(&["lock", "show_desktop", "snip", "settings", "task_manager"]),
            SideItem::Divider,
            action("this_pc"),
            action("file_explorer"),
            action("user_folder"),
            action("downloads"),
            action("documents"),
        ]
    }

    #[test]
    fn a_sixth_icon_on_a_full_row_is_refused_and_says_so() {
        let refused = edited(&panel(), SideEdit::IntoRow { from: 2, row: 0, position: 5 });
        assert_eq!(refused, Err(SideRefusal::RowFull));
        let into = vec![row(&["lock"]), action("snip")];
        let moved = edited(&into, SideEdit::IntoRow { from: 1, row: 0, position: 0 });
        assert_eq!(moved, Ok(vec![row(&["snip", "lock"])]));
        let twice = vec![row(&["lock"]), action("lock")];
        assert_eq!(edited(&twice, SideEdit::IntoRow { from: 1, row: 0, position: 1 }), Err(SideRefusal::Held));
    }

    #[test]
    fn removing_an_icon_row_puts_its_icons_back_as_actions_where_it_was() {
        let done = apply_side_edit(&panel(), &shows, &SideEdit::Remove { index: 0 }).expect("removed");
        assert_eq!(done.done, SideDone::RemovedRow(5));
        assert!(done.items[..5].iter().all(|item| matches!(item, SideItem::Action(_))));
        assert_eq!(done.items[5], SideItem::Divider);
        let empty = vec![SideItem::Icons(Vec::new()), action("lock")];
        assert_eq!(edited(&empty, SideEdit::Remove { index: 0 }), Ok(vec![action("lock")]));
    }

    #[test]
    fn reordering_moves_one_item_one_step_and_a_move_past_either_end_changes_nothing() {
        let up = edited(&panel(), SideEdit::Move { from: 6, to: 3 }).expect("moved");
        assert_eq!(up[3], action("documents"));
        assert_eq!(edited(&panel(), SideEdit::Move { from: 6, to: 7 }), Err(SideRefusal::Unchanged));
        assert_eq!(edited(&panel(), SideEdit::Move { from: 0, to: 0 }), Err(SideRefusal::Unchanged));
        assert_eq!(edited(&panel(), SideEdit::Move { from: 9, to: 0 }), Err(SideRefusal::Unchanged));
    }

    #[test]
    fn what_start_leaves_off_keeps_its_place_through_every_edit() {
        let items = vec![
            action("lock"),
            SideItem::Unreadable("old chip".to_owned()),
            action("gone"),
            action("snip"),
            SideItem::Icons(vec![builtin("gone"), builtin("calculator"), builtin("run_dialog")]),
        ];
        // Shown: lock, snip, the row of two.
        let moved = edited(&items, SideEdit::Move { from: 1, to: 0 }).expect("moved");
        assert_eq!(moved[0], action("snip"));
        assert_eq!(moved[2..4], [SideItem::Unreadable("old chip".to_owned()), action("gone")]);
        let icon = edited(&items, SideEdit::RemoveIcon { index: 2, entry: 0 }).expect("removed");
        assert_eq!(icon[4], SideItem::Icons(vec![builtin("gone"), builtin("run_dialog")]));
        let out = edited(&items, SideEdit::IconOut { index: 2, entry: 1, at: 1 }).expect("out");
        assert_eq!(out[3], action("run_dialog"), "before snip, after what Start leaves off");
    }

    #[test]
    fn an_icon_moves_in_its_row_and_across_and_an_emptied_row_goes() {
        let items = vec![row(&["lock", "snip", "calculator"]), action("this_pc"), row(&["emoji_panel"])];
        let right = edited(&items, SideEdit::MoveIcon { index: 0, from: 1, to: 2 }).expect("moved");
        assert_eq!(right[0], row(&["lock", "calculator", "snip"]));
        let same = edited(&items, SideEdit::IconAcross { index: 0, entry: 0, row: 0, position: 3 }).expect("moved");
        assert_eq!(same[0], row(&["snip", "calculator", "lock"]));
        let across = edited(&items, SideEdit::IconAcross { index: 2, entry: 0, row: 0, position: 1 }).expect("moved");
        assert_eq!(across, vec![row(&["lock", "emoji_panel", "snip", "calculator"]), action("this_pc")]);
        let out = edited(&items, SideEdit::IconOut { index: 2, entry: 0, at: 1 }).expect("out");
        assert_eq!(out, vec![row(&["lock", "snip", "calculator"]), action("emoji_panel"), action("this_pc")]);
    }

    #[test]
    fn show_as_an_icon_joins_the_row_above_or_starts_one_and_show_with_its_name_undoes_it() {
        let items = vec![row(&["lock"]), action("snip"), action("calculator")];
        let joined = edited(&items, SideEdit::ShowAsIcon { index: 1 }).expect("joined");
        assert_eq!(joined, vec![row(&["lock", "snip"]), action("calculator")]);
        let started = edited(&items, SideEdit::ShowAsIcon { index: 2 }).expect("started");
        assert_eq!(started[2], row(&["calculator"]));
        let full = edited(&panel(), SideEdit::ShowAsIcon { index: 2 }).expect("its own row");
        assert_eq!(full[2], row(&["this_pc"]));
        let named = edited(&joined, SideEdit::ShowWithName { index: 0, entry: 1 }).expect("named");
        assert_eq!(named, items);
        let alone = edited(&[row(&["lock"])], SideEdit::ShowWithName { index: 0, entry: 0 }).expect("named");
        assert_eq!(alone, vec![action("lock")]);
    }

    #[test]
    fn an_insert_lands_before_the_place_or_at_the_end_and_never_past_the_cap() {
        let added = apply_side_edit(&panel(), &shows, &SideEdit::Insert { at: 99, item: action("calculator") });
        let added = added.expect("added");
        assert_eq!((added.items.last(), added.done), (Some(&action("calculator")), SideDone::Added(builtin("calculator"))));
        let row = edited(&panel(), SideEdit::Insert { at: 1, item: SideItem::Icons(Vec::new()) }).expect("a row");
        assert_eq!(row[1], SideItem::Icons(Vec::new()));
        assert_eq!(edited(&panel(), SideEdit::Insert { at: 0, item: action("this_pc") }), Err(SideRefusal::Held));
        let full = vec![SideItem::Divider; 32];
        assert_eq!(edited(&full, SideEdit::Insert { at: 0, item: SideItem::Divider }), Err(SideRefusal::PanelFull));
        assert_eq!(edited(&full, SideEdit::Remove { index: 0 }).map(|items| items.len()), Ok(31));
    }

    #[test]
    fn an_entry_shows_once_on_every_path_that_adds_it_or_brings_it_out_of_a_row() {
        let items = vec![row(&["lock"]), action("snip")];
        let insert = SideEdit::Insert { at: 2, item: action("lock") };
        assert_eq!(edited(&items, insert), Err(SideRefusal::Held), "an action of an icon");
        let icon = SideEdit::InsertIcon { row: 0, position: 0, entry: builtin("snip") };
        assert_eq!(edited(&items, icon), Err(SideRefusal::Held), "an icon of an action");
        let twice = vec![row(&["lock"]), action("snip"), action("lock")];
        assert_eq!(edited(&twice, SideEdit::Remove { index: 0 }), Err(SideRefusal::Held), "a row spilling a held icon");
        assert_eq!(edited(&twice, SideEdit::ShowWithName { index: 0, entry: 0 }), Err(SideRefusal::Held));
        assert_eq!(edited(&twice, SideEdit::IconOut { index: 0, entry: 0, at: 1 }), Err(SideRefusal::Held));
        let across = vec![row(&["lock"]), row(&["lock", "snip"])];
        let edit = SideEdit::IconAcross { index: 1, entry: 0, row: 0, position: 0 };
        assert_eq!(edited(&across, edit), Err(SideRefusal::Held), "into a row that shows it");
        assert_eq!(edited(&twice, SideEdit::Remove { index: 2 }), Ok(vec![row(&["lock"]), action("snip")]), "taking one off");
    }

    #[test]
    fn taking_off_a_row_never_grows_the_panel_past_the_cap_or_past_what_it_held() {
        let mut full = vec![row(&["lock", "snip", "calculator", "settings", "terminal"])];
        full.extend(vec![SideItem::Divider; 31]);
        assert_eq!(edited(&full, SideEdit::Remove { index: 0 }), Err(SideRefusal::PanelFull));
        assert!(edited(&full, SideEdit::RemoveIcon { index: 0, entry: 0 }).is_ok(), "its icons go one by one");
        let mut long = vec![row(&["lock"])];
        long.extend(vec![SideItem::Divider; 33]);
        assert_eq!(edited(&long, SideEdit::Remove { index: 0 }).map(|items| items.len()), Ok(34), "a list read longer keeps its length");
    }
}
