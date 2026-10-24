//! The side panel's edits, each built from the list `settings.ini` holds now
//! (the default list when it holds none, the retired `band` read as its
//! first icon row), never from one resolved earlier, so no edit can drop an
//! item another just added. Every write takes the retired `band` out in the
//! same step. A quick command or routine is put at the end, or taken off
//! wherever it shows, an icon row it empties going with it. An app, file or
//! folder put on the panel, from Start or from Settings, is a quick command
//! that opens the path, made behind the scenes and put at the end in one
//! step; it asks before its first run like any other.

// -- Crate Imports --
use super::record_id::{IdDrawer, IdSource};
use crate::config::look::{BandEntry, SIDE_ITEMS_CAP, SideItem};
use crate::config::settings::{Edit, SettingsStore, StoreOperation};

/// One change to the side panel from a result's menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SideEntryChange {
    /// An action at the end, unless one already runs it.
    Add(BandEntry),
    /// Every item that runs it taken off.
    Remove(BandEntry),
}

/// Why a change to the side panel is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideRefusal {
    /// It changes nothing: nothing holds it, it is already where it would
    /// go, or the path is blank.
    Unchanged,
    /// The panel holds as many items as an edit makes.
    PanelFull,
    /// The icon row holds as many icons as an edit makes.
    RowFull,
    /// The entry is on the panel already, as an action or an icon: an entry
    /// shows once.
    Held,
    /// A `config.ini` launcher, which no item runs.
    Launcher,
    /// A Hexway action that ends the session, which stays in its menu.
    EndsSession,
}

/// The side panel as `store` holds it, or the default list.
pub fn written_side_items(store: &SettingsStore) -> Vec<SideItem> {
    store
        .look()
        .start_side_items
        .clone()
        .unwrap_or_else(SideItem::default_items)
}

/// `items` without `entry`, or with `into` in its place; an icon row left
/// empty by it goes too. `None` when nothing holds it.
pub(in crate::config) fn side_items_without(
    items: &[SideItem],
    entry: &BandEntry,
    into: Option<&BandEntry>,
) -> Option<Vec<SideItem>> {
    if !items.iter().any(|item| item.entries().contains(entry)) {
        return None;
    }
    let moved = |held: &BandEntry| match into {
        _ if held != entry => Some(held.clone()),
        Some(into) => Some(into.clone()),
        None => None,
    };
    let written = items
        .iter()
        .filter_map(|item| match item {
            SideItem::Action(held) => moved(held).map(SideItem::Action),
            SideItem::Icons(entries) if entries.contains(entry) => {
                let kept: Vec<BandEntry> = entries.iter().filter_map(moved).collect();
                (!kept.is_empty()).then_some(SideItem::Icons(kept))
            }
            other => Some(other.clone()),
        })
        .collect();
    Some(written)
}

/// The operations making `change` on the side panel `store` holds, and the
/// entry it adds or takes off; refused when it changes nothing, or would
/// make the panel longer than an edit makes it.
pub fn side_entry_change(
    store: &SettingsStore,
    change: SideEntryChange,
) -> Result<(Vec<StoreOperation>, BandEntry), SideRefusal> {
    let mut items = written_side_items(store);
    let entry = match change {
        SideEntryChange::Add(entry) => {
            if items.iter().any(|item| item.entries().contains(&entry)) {
                return Err(SideRefusal::Held);
            }
            if items.len() >= SIDE_ITEMS_CAP {
                return Err(SideRefusal::PanelFull);
            }
            items.push(SideItem::Action(entry.clone()));
            entry
        }
        SideEntryChange::Remove(entry) => {
            items = side_items_without(&items, &entry, None).ok_or(SideRefusal::Unchanged)?;
            entry
        }
    };
    Ok((Edit::SideItems(items).operations(), entry))
}

/// The operations that add a command opening `path` and put it as an
/// action at the end of the panel, with the command's name; refused for a
/// blank path or a full panel.
pub fn add_path_to_side(
    store: &SettingsStore,
    path: &str,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Result<(Vec<StoreOperation>, String), SideRefusal> {
    let path = path.trim();
    if path.is_empty() {
        return Err(SideRefusal::Unchanged);
    }
    let mut items = written_side_items(store);
    if items.len() >= SIDE_ITEMS_CAP {
        return Err(SideRefusal::PanelFull);
    }
    let id = IdDrawer::new(source, store.start().span_names(), held_ids).draw();
    items.push(SideItem::Action(BandEntry::Command(id.clone())));
    let name = path_name(path);
    let section = format!("command.{id}");
    let lines = vec![
        format!("[{section}]"),
        "kind = open".to_owned(),
        format!("name = {name}"),
        format!("target = path:{path}"),
    ];
    let mut operations = vec![StoreOperation::InsertRecord {
        section,
        lines,
        after: None,
    }];
    operations.extend(Edit::SideItems(items).operations());
    Ok((operations, name))
}

/// What a command opening `path` is called: its last part, a file without
/// its extension, a drive as its letter.
pub fn path_name(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    let last = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    let stem = match last.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty() && !extension.is_empty() && extension.len() <= 4 =>
        {
            stem
        }
        _ => last,
    };
    if stem.is_empty() {
        trimmed.to_owned()
    } else {
        stem.to_owned()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SideEntryChange, SideRefusal, add_path_to_side, path_name, side_entry_change, written_side_items};
    use crate::config::look::{BandEntry, SideItem};
    use crate::config::start::IdSource;
    use crate::config::{SettingsStore, StoreOperation, store_from_text};

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn applied(store: &SettingsStore, operations: &[StoreOperation]) -> SettingsStore {
        store.with_operations(operations).expect("it applies").0
    }

    fn command(id: &str) -> BandEntry {
        BandEntry::Command(id.to_owned())
    }

    #[test]
    fn a_path_is_named_by_its_last_part_without_the_extension() {
        assert_eq!(path_name(r"C:\Tools\notepad++.exe"), "notepad++");
        assert_eq!(path_name(r"F:\Dev\hexway\"), "hexway");
        assert_eq!(path_name(r"C:\Users\Lena\Desktop\Code.lnk"), "Code");
        assert_eq!(path_name(r"D:\"), "D:");
        assert_eq!(path_name(r"C:\Data\archive.2024"), "archive");
        assert_eq!(path_name(r"C:\Data\.config"), ".config");
    }

    #[test]
    fn the_first_write_takes_the_band_out_and_keeps_what_it_showed() {
        let store = store_from_text("[start]\nband = builtin:lock, command.c1\n[command.c1]\nkind = search\nquery = x\n");
        let before = written_side_items(&store);
        assert_eq!(before[0], SideItem::Icons(vec![BandEntry::Builtin("lock".to_owned()), command("c1")]));
        let again = side_entry_change(&store, SideEntryChange::Add(command("c1")));
        assert_eq!(again.map(|_| ()), Err(SideRefusal::Held), "an entry shows once");
        let (operations, _) = side_entry_change(&store, SideEntryChange::Add(command("c2"))).expect("a change");
        let after = applied(&store, &operations);
        let text = after.line_texts().join("\n");
        assert!(!text.contains("band ="), "{text}");
        let written = written_side_items(&after);
        assert_eq!(written[..before.len()], before[..]);
        assert_eq!(written.last(), Some(&SideItem::Action(command("c2"))));
    }

    #[test]
    fn taking_an_entry_off_leaves_every_other_item_and_an_emptied_row_goes() {
        let store = store_from_text("[start]\nside_items = icons: command.c1, divider, command.c1, routine.r1\n");
        let (operations, _) = side_entry_change(&store, SideEntryChange::Remove(command("c1"))).expect("a change");
        let after = written_side_items(&applied(&store, &operations));
        assert_eq!(after, [SideItem::Divider, SideItem::Action(BandEntry::Routine("r1".to_owned()))]);
        let gone = side_entry_change(&store, SideEntryChange::Remove(command("gone")));
        assert_eq!(gone.map(|_| ()), Err(SideRefusal::Unchanged));
    }

    #[test]
    fn a_full_panel_refuses_and_says_so() {
        let full = vec!["divider"; 32].join(", ");
        let store = store_from_text(&format!("[start]\nside_items = {full}\n"));
        let more = side_entry_change(&store, SideEntryChange::Add(command("c1")));
        assert_eq!(more.map(|_| ()), Err(SideRefusal::PanelFull));
        let path = add_path_to_side(&store, r"C:\x", &mut Counting(0), &[]);
        assert_eq!(path.map(|_| ()), Err(SideRefusal::PanelFull));
    }

    #[test]
    fn an_unwritable_item_never_blocks_a_write_and_is_left_off_it() {
        let store = store_from_text("[start]\nside_items = builtin:lock, bad\u{7}entry\n");
        assert_eq!(written_side_items(&store)[1], SideItem::Unreadable("bad\u{7}entry".to_owned()));
        let (operations, _) = side_entry_change(&store, SideEntryChange::Add(command("c1"))).expect("a change");
        let after = written_side_items(&applied(&store, &operations));
        assert_eq!(after, [SideItem::Action(BandEntry::Builtin("lock".to_owned())), SideItem::Action(command("c1"))]);
    }

    #[test]
    fn a_path_lands_as_a_command_and_an_action_at_the_end() {
        let store = store_from_text(
            "[start]\nside_items = icons: builtin:lock, divider\n[command.00000001]\nkind = search\nquery = x\n",
        );
        let (operations, name) = add_path_to_side(&store, r"F:\Dev\hexway", &mut Counting(0), &[]).expect("added");
        assert_eq!(name, "hexway");
        let after = applied(&store, &operations);
        let items = written_side_items(&after);
        assert_eq!(items[2], SideItem::Action(command("00000002")));
        assert_eq!(items[0], SideItem::Icons(vec![BandEntry::Builtin("lock".to_owned())]));
        assert_eq!(after.start().commands()[1].name, "hexway");
        let blank = add_path_to_side(&store, "  ", &mut Counting(0), &[]);
        assert_eq!(blank.map(|_| ()), Err(SideRefusal::Unchanged));
    }
}
