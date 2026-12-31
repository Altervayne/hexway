//! The ring's edits, each one step built from the records `settings.ini`
//! holds now. A new item takes the first free slot of its ring, or the place
//! asked for; a move swaps with what it lands on; a removed item leaves its
//! slot free until it is closed; removing an item removes the items of its
//! second ring.

// -- Crate Imports --
use super::records::{RingContent, ring_record};
use super::slots::Slots;
use super::target::RingTarget;
use crate::config::records::{RecordClass, header_parent, record_class_of};
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, IdSource};

/// One change to a ring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RingEdit {
    Add {
        target: RingTarget,
        /// Blank writes none.
        label: String,
        target_path: Option<String>,
    },
    /// An item that opens a second ring, under this name.
    AddSecond { name: String },
    /// `add`, an `Add` or an `AddSecond`, at this place. A slot that holds an
    /// item has it replaced.
    At { spot: RingSpot, add: Box<RingEdit> },
    Remove { id: String },
    Move { id: String, slot: u8 },
    /// What slot `from` holds, an item or nothing, goes just before slot
    /// `before`.
    Shift { from: u8, before: u8 },
    /// The item goes to the first ring (`to` is `None`) or to the second ring
    /// the item `to` opens, and its slot here stays free. A slot that holds
    /// an item takes it just before that one.
    Transfer { id: String, to: Option<String>, spot: RingSpot },
    /// The free slot `slot` leaves the ring.
    Close { slot: u8 },
}

/// A place in a ring, its slots counted from 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RingSpot {
    /// The first free slot.
    #[default]
    Free,
    Slot(u8),
    /// Between the slot before this one and this one; one past the last slot
    /// is after it.
    Before(u8),
}

/// Why a change to a ring is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingRefusal {
    /// It changes nothing: no such item, ring or slot, the place it is in
    /// already, or a blank name.
    Unchanged,
    /// Every slot is taken.
    Full,
    /// A second ring holds no second ring.
    TooDeep,
    /// A Hexway action that ends the session.
    EndsSession,
}

/// The operations making `edit` on the first ring of `store`, or on the
/// second ring `parent` opens, and the id of the item it adds, takes off or
/// moves; empty for a change of free slots alone.
pub fn ring_edit(
    store: &SettingsStore,
    parent: Option<&str>,
    edit: RingEdit,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Result<(Vec<StoreOperation>, String), RingRefusal> {
    let mut ring = Slots::of(store.ring(), parent).ok_or(RingRefusal::Unchanged)?;
    let mut draw = || IdDrawer::new(source, store.start().span_names(), held_ids).draw();
    let (spot, add) = match edit {
        RingEdit::Add { .. } | RingEdit::AddSecond { .. } => (RingSpot::Free, edit),
        RingEdit::At { spot, add } => (spot, *add),
        RingEdit::Remove { id } => {
            let slot = ring.slot_of(&id).ok_or(RingRefusal::Unchanged)?;
            let mut operations = removal(store, parent, &id);
            ring.set(slot, None);
            operations.extend(ring.written());
            return Ok((operations, id));
        }
        RingEdit::Move { id, slot } => {
            let from = ring.slot_of(&id).ok_or(RingRefusal::Unchanged)?;
            if slot == from || !(1..=ring.most()).contains(&slot) {
                return Err(RingRefusal::Unchanged);
            }
            ring.swap(from, slot);
            return Ok((ring.written(), id));
        }
        RingEdit::Shift { from, before } => {
            let id = ring.held(from).unwrap_or_default().to_owned();
            return ring.shift(from, before).then(|| (ring.written(), id)).ok_or(RingRefusal::Unchanged);
        }
        RingEdit::Close { slot } => {
            return ring.close(slot).then(|| (ring.written(), String::new())).ok_or(RingRefusal::Unchanged);
        }
        RingEdit::Transfer { id, to, spot } => {
            let (from, to) = (ring, to.as_deref());
            return transfer(store, from, parent, &id, to, spot, draw());
        }
    };
    let keys = keys_of(parent, add)?;
    let id = draw();
    let (slot, replaced) = put(&mut ring, spot, &id)?;
    let mut operations = replaced.map_or_else(Vec::new, |replaced| removal(store, parent, &replaced));
    operations.extend(ring.written());
    operations.push(insert(ring_record(parent, &id), slot, keys));
    Ok((operations, id))
}

/// The keys a new item's record holds, besides its slot.
fn keys_of(parent: Option<&str>, add: RingEdit) -> Result<Vec<(&'static str, String)>, RingRefusal> {
    match add {
        RingEdit::Add { target, label, target_path } => {
            if target.ends_session() {
                return Err(RingRefusal::EndsSession);
            }
            let mut keys = vec![("target", target.to_text())];
            keys.extend(Some(label.trim()).filter(|label| !label.is_empty()).map(|label| ("label", label.to_owned())));
            keys.extend(target_path.map(|path| ("target_path", path)));
            Ok(keys)
        }
        RingEdit::AddSecond { name } => {
            if parent.is_some() {
                return Err(RingRefusal::TooDeep);
            }
            let name = name.trim();
            let keys = vec![("name", name.to_owned())];
            (!name.is_empty()).then_some(keys).ok_or(RingRefusal::Unchanged)
        }
        _ => Err(RingRefusal::Unchanged),
    }
}

/// Give the item `id` the place `spot` of `ring`: the slot it takes, and the
/// item that held it and gives it up.
fn put(ring: &mut Slots<'_>, spot: RingSpot, id: &str) -> Result<(u8, Option<String>), RingRefusal> {
    let slot = match spot {
        RingSpot::Free => ring.first_free().ok_or(RingRefusal::Full)?,
        RingSpot::Slot(slot) if (1..=ring.most()).contains(&slot) => slot,
        RingSpot::Before(before) if (1..=ring.count() + 1).contains(&before) => {
            return ring.insert(before, id.to_owned()).map(|slot| (slot, None)).ok_or(RingRefusal::Full);
        }
        RingSpot::Slot(_) | RingSpot::Before(_) => return Err(RingRefusal::Unchanged),
    };
    let replaced = ring.held(slot).map(str::to_owned);
    ring.set(slot, Some(id.to_owned()));
    Ok((slot, replaced))
}

/// The item `id` of the ring `from` rewritten as `new` in the ring `to`
/// opens, with every key its record had.
fn transfer(
    store: &SettingsStore,
    mut from: Slots<'_>,
    parent: Option<&str>,
    id: &str,
    to: Option<&str>,
    spot: RingSpot,
    new: String,
) -> Result<(Vec<StoreOperation>, String), RingRefusal> {
    let slot = from.slot_of(id).ok_or(RingRefusal::Unchanged)?;
    if parent == to {
        return Err(RingRefusal::Unchanged);
    }
    let second = from.items.iter().any(|item| item.id == id && matches!(item.content, RingContent::Second { .. }));
    if second && to.is_some() {
        return Err(RingRefusal::TooDeep);
    }
    let mut ring = Slots::of(store.ring(), to).ok_or(RingRefusal::Unchanged)?;
    let spot = match spot {
        RingSpot::Slot(taken) if ring.held(taken).is_some() => RingSpot::Before(taken),
        spot => spot,
    };
    let (taken, _) = put(&mut ring, spot, &new)?;
    let old = ring_record(parent, id);
    let held = store.record_keys(&|name| name.eq_ignore_ascii_case(&old));
    let keys: Vec<(&str, String)> = held
        .iter()
        .flat_map(|(_, keys)| keys)
        .filter(|(key, _)| !["slot", "name", "slots"].iter().any(|left| key.eq_ignore_ascii_case(left)))
        .map(|(key, value)| (key.as_str(), value.clone()))
        .collect();
    from.set(slot, None);
    let mut operations = vec![StoreOperation::RemoveRecord { section: old.clone() }];
    operations.extend(from.written());
    operations.extend(ring.written());
    operations.push(insert(ring_record(to, &new), taken, keys));
    Ok((operations, new))
}

/// The removal of the item `id` of the ring `parent` opens, and of its second
/// ring.
fn removal(store: &SettingsStore, parent: Option<&str>, id: &str) -> Vec<StoreOperation> {
    let mut operations = Vec::new();
    if parent.is_none() {
        operations.extend(inner_removals(store, id));
    }
    operations.push(StoreOperation::RemoveRecord { section: ring_record(parent, id) });
    operations
}

/// The insert of the record `section` in `slot`, holding `keys`.
pub(super) fn insert(section: String, slot: u8, keys: Vec<(&str, String)>) -> StoreOperation {
    let mut lines = vec![format!("[{section}]"), format!("slot = {slot}")];
    lines.extend(keys.into_iter().map(|(key, value)| format!("{key} = {value}")));
    StoreOperation::InsertRecord { section, lines, after: None }
}

/// The removal of every record, of any health, under the item `id`.
fn inner_removals<'a>(store: &'a SettingsStore, id: &str) -> impl Iterator<Item = StoreOperation> + 'a {
    let parent = format!("ring_item.{id}");
    store
        .start()
        .span_names()
        .iter()
        .filter(move |name| {
            record_class_of(name) == Some(RecordClass::RingInner) && header_parent(name).as_ref() == Some(&parent)
        })
        .map(|name| StoreOperation::RemoveRecord { section: name.clone() })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RingEdit, RingRefusal, RingSpot, ring_edit};
    use crate::config::ring::{RingContent, RingTarget};
    use crate::config::start::{IdSource, TileTarget};
    use crate::config::{History, SettingsStore, Step, StepDirection, StoreOperation, plan_step, store_from_text};

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn builtin(token: &str) -> RingEdit {
        RingEdit::Add {
            target: RingTarget::Tile(TileTarget::Builtin(token.to_owned())),
            label: String::new(),
            target_path: None,
        }
    }

    fn edited(store: &SettingsStore, parent: Option<&str>, edit: RingEdit, ids: &mut Counting) -> (SettingsStore, String) {
        let (operations, id) = ring_edit(store, parent, edit, ids, &[]).expect("a change");
        (store.with_operations(&operations).expect("applies").0, id)
    }

    /// Apply `operations` as one step and walk it back.
    fn undone(store: &SettingsStore, operations: &[StoreOperation]) -> SettingsStore {
        let (after, changes) = store.with_operations(operations).expect("applies");
        let mut history = History::new();
        history.record(Step { label: String::new(), changes });
        let step = history.take_undo().expect("one step");
        let plan = plan_step(&step, &after, StepDirection::Undo);
        assert_eq!(plan.skipped, 0);
        after.with_operations(&plan.operations).expect("applies").0
    }

    const TEXT: &str = "[look]\nform = docked\n\n[ring_item.a]\nslot = 1\nname = Capture\nlater = kept\n\n\
        [ring_inner.a.b]\nslot = 1\ntarget = builtin:snip\n\n[ring_inner.a.c]\nslot = 2\ntarget = builtin:lock\n\n\
        [ring_item.d]\nslot = 2\ntarget = builtin:lock\n";

    #[test]
    fn a_new_item_takes_the_first_free_slot_and_reads_back() {
        let mut ids = Counting(0);
        let store = store_from_text(TEXT);
        let (after, id) = edited(&store, None, builtin("measure"), &mut ids);
        let item = after.ring().items().iter().find(|item| item.id == id).expect("added");
        assert_eq!(item.slot, 3);
        let (after, inner) = edited(&after, Some("a"), builtin("measure"), &mut ids);
        assert_eq!(after.ring().ring(Some("a")).expect("a ring")[2].id, inner);
        let app = RingEdit::Add {
            target: RingTarget::Tile(TileTarget::App("Pkg!App".to_owned())),
            label: " Mail ".to_owned(),
            target_path: Some(r"C:\mail.exe".to_owned()),
        };
        let (after, _) = edited(&after, None, app, &mut ids);
        let RingContent::Pick(pick) = &after.ring().items()[3].content else {
            panic!("a pick");
        };
        assert_eq!((pick.label.as_deref(), pick.target_path.as_deref()), (Some("Mail"), Some(r"C:\mail.exe")));
        assert!(after.line_texts().iter().any(|line| line == "later = kept"));
    }

    #[test]
    fn removing_an_item_removes_its_inner_items_and_one_undo_brings_all_back() {
        let store = store_from_text(TEXT);
        let remove = RingEdit::Remove { id: "a".to_owned() };
        let (operations, _) = ring_edit(&store, None, remove, &mut Counting(0), &[]).expect("a change");
        let after = store.with_operations(&operations).expect("applies").0;
        assert!(!after.line_texts().iter().any(|line| line.starts_with("[ring_inner.")));
        assert_eq!(after.ring().items().len(), 1);
        let back = undone(&store, &operations);
        assert_eq!(back.ring(), store.ring());
        assert_eq!(back.line_texts(), store.line_texts());
    }

    #[test]
    fn a_move_writes_slots_only_and_swaps_with_the_item_it_lands_on() {
        let store = store_from_text(TEXT);
        let swap = RingEdit::Move { id: "d".to_owned(), slot: 1 };
        let (operations, _) = ring_edit(&store, None, swap, &mut Counting(0), &[]).expect("a change");
        assert!(operations.iter().all(|operation| matches!(operation, StoreOperation::SetKey { key, .. } if key == "slot")));
        let after = store.with_operations(&operations).expect("applies").0;
        let order: Vec<&str> = after.ring().items().iter().map(|item| item.id.as_str()).collect();
        assert_eq!(order, ["d", "a"]);
        assert_eq!(undone(&store, &operations).line_texts(), store.line_texts());
    }

    #[test]
    fn what_cannot_be_done_is_refused() {
        let store = store_from_text(TEXT);
        let refused = |parent, edit| ring_edit(&store, parent, edit, &mut Counting(0), &[]).map(|_| ());
        assert_eq!(refused(None, builtin("shut_down")), Err(RingRefusal::EndsSession));
        let second = RingEdit::AddSecond { name: "x".to_owned() };
        assert_eq!(refused(Some("a"), second), Err(RingRefusal::TooDeep));
        assert_eq!(refused(None, RingEdit::AddSecond { name: " ".to_owned() }), Err(RingRefusal::Unchanged));
        assert_eq!(refused(Some("d"), builtin("lock")), Err(RingRefusal::Unchanged));
        let still = RingEdit::Move { id: "a".to_owned(), slot: 1 };
        assert_eq!(refused(None, still), Err(RingRefusal::Unchanged));
        let mut full = store_from_text("");
        let mut ids = Counting(0);
        for _ in 0..8 {
            full = edited(&full, None, builtin("lock"), &mut ids).0;
        }
        let ninth = ring_edit(&full, None, builtin("lock"), &mut ids, &[]).map(|_| ());
        assert_eq!(ninth, Err(RingRefusal::Full));
    }

    /// What each slot of a ring opens, `-` for a free one.
    fn shape(store: &SettingsStore, parent: Option<&str>) -> Vec<String> {
        let items = store.ring().ring(parent).expect("a ring");
        let named = |content: &RingContent| match content {
            RingContent::Second { name, .. } => name.clone(),
            RingContent::Pick(pick) => match &pick.target {
                Some(RingTarget::Tile(TileTarget::Builtin(token))) => token.clone(),
                _ => "?".to_owned(),
            },
        };
        (1..=store.ring().count(parent))
            .map(|slot| items.iter().find(|item| item.slot == slot).map_or_else(|| "-".to_owned(), |item| named(&item.content)))
            .collect()
    }

    /// One edit as a step, checked to undo back to the very file.
    fn stepped(store: &SettingsStore, parent: Option<&str>, edit: RingEdit) -> SettingsStore {
        let (operations, _) = ring_edit(store, parent, edit, &mut Counting(100), &[]).expect("a change");
        // A section taken out comes back at the end, and an emptied one stays.
        let sorted = |store: &SettingsStore| {
            let mut lines = store.line_texts().to_vec();
            lines.retain(|line| !line.is_empty() && line != "[quick_ring]");
            lines.sort();
            lines
        };
        let back = undone(store, &operations);
        assert_eq!((back.ring(), sorted(&back)), (store.ring(), sorted(store)), "one undo step");
        store.with_operations(&operations).expect("applies").0
    }

    fn at(spot: RingSpot, token: &str) -> RingEdit {
        RingEdit::At { spot, add: Box::new(builtin(token)) }
    }

    fn id_at(store: &SettingsStore, parent: Option<&str>, slot: u8) -> String {
        let items = store.ring().ring(parent).expect("a ring");
        items.iter().find(|item| item.slot == slot).expect("held").id.clone()
    }

    fn filled(tokens: &[&str]) -> SettingsStore {
        let mut store = store_from_text("");
        let mut ids = Counting(0);
        for token in tokens {
            store = edited(&store, None, builtin(token), &mut ids).0;
        }
        store
    }

    const EIGHT: [&str; 8] = ["lock", "measure", "snip", "a1", "a2", "a3", "a4", "a5"];

    #[test]
    fn a_removed_item_leaves_its_slot_free_at_both_ends_until_it_is_closed() {
        let store = filled(&["lock", "measure", "snip"]);
        let last = stepped(&store, None, RingEdit::Remove { id: id_at(&store, None, 3) });
        assert_eq!(shape(&last, None), ["lock", "measure", "-"]);
        assert!(last.line_texts().iter().any(|line| line == "slots = 3"));
        let first = stepped(&last, None, RingEdit::Remove { id: id_at(&last, None, 1) });
        assert_eq!(shape(&first, None), ["-", "measure", "-"]);
        let closed = stepped(&first, None, RingEdit::Close { slot: 3 });
        assert_eq!(shape(&closed, None), ["-", "measure"]);
        assert!(!closed.line_texts().iter().any(|line| line.starts_with("slots")), "no free slot ends it");
        assert_eq!(shape(&stepped(&first, None, RingEdit::Close { slot: 1 }), None), ["measure", "-"]);
        let empty = stepped(&first, None, RingEdit::Remove { id: id_at(&first, None, 2) });
        assert_eq!(shape(&empty, None), [""; 0]);
        assert!(!empty.line_texts().iter().any(|line| line.starts_with("slots")));
        for slot in [0, 2, 9] {
            let refused = ring_edit(&first, None, RingEdit::Close { slot }, &mut Counting(0), &[]);
            assert_eq!(refused.map(|_| ()), Err(RingRefusal::Unchanged), "slot {slot} is not free");
        }
    }

    #[test]
    fn an_item_is_added_at_the_slot_asked_for_and_replaces_what_it_holds() {
        let store = filled(&["lock", "measure"]);
        assert_eq!(shape(&stepped(&store, None, at(RingSpot::Slot(5), "snip")), None), ["lock", "measure", "-", "-", "snip"]);
        assert_eq!(shape(&stepped(&store, None, at(RingSpot::Slot(1), "snip")), None), ["snip", "measure"]);
        let second = stepped(&store_from_text(TEXT), None, at(RingSpot::Slot(1), "snip"));
        assert_eq!(shape(&second, None), ["snip", "lock"]);
        assert!(!second.line_texts().iter().any(|line| line.starts_with("[ring_inner.")), "its second ring goes too");
        let ninth = ring_edit(&store, None, at(RingSpot::Slot(9), "snip"), &mut Counting(0), &[]);
        assert_eq!(ninth.map(|_| ()), Err(RingRefusal::Unchanged));
    }

    #[test]
    fn an_insert_uses_the_nearest_free_slot_first_and_is_refused_with_none_left() {
        let store = filled(&["lock", "measure", "snip"]);
        assert_eq!(shape(&stepped(&store, None, at(RingSpot::Before(1), "new")), None), ["new", "lock", "measure", "snip"]);
        assert_eq!(shape(&stepped(&store, None, at(RingSpot::Before(4), "new")), None), ["lock", "measure", "snip", "new"]);
        let gapped = stepped(&store, None, RingEdit::Remove { id: id_at(&store, None, 3) });
        let inserted = stepped(&gapped, None, at(RingSpot::Before(1), "new"));
        assert_eq!(shape(&inserted, None), ["new", "lock", "measure"]);
        let gapped = stepped(&store, None, RingEdit::Remove { id: id_at(&store, None, 1) });
        assert_eq!(shape(&stepped(&gapped, None, at(RingSpot::Before(3), "new")), None), ["measure", "new", "snip"]);
        let full = filled(&EIGHT);
        for before in [1, 9] {
            let refused = ring_edit(&full, None, at(RingSpot::Before(before), "new"), &mut Counting(0), &[]);
            assert_eq!(refused.map(|_| ()), Err(RingRefusal::Full));
        }
        let room = stepped(&full, None, RingEdit::Remove { id: id_at(&full, None, 8) });
        assert_eq!(shape(&stepped(&room, None, at(RingSpot::Before(1), "new")), None)[..3], ["new", "lock", "measure"]);
    }

    #[test]
    fn a_shift_takes_items_and_free_slots_between_two_others() {
        let store = filled(&["lock", "measure", "snip"]);
        let store = stepped(&store, None, RingEdit::Remove { id: id_at(&store, None, 2) });
        assert_eq!(shape(&stepped(&store, None, RingEdit::Shift { from: 3, before: 1 }), None), ["snip", "lock", "-"]);
        assert_eq!(shape(&stepped(&store, None, RingEdit::Shift { from: 1, before: 4 }), None), ["-", "snip", "lock"]);
        assert_eq!(shape(&stepped(&store, None, RingEdit::Shift { from: 2, before: 1 }), None), ["-", "lock", "snip"]);
        for (from, before) in [(1, 1), (1, 2), (4, 1), (1, 5), (0, 1)] {
            let refused = ring_edit(&store, None, RingEdit::Shift { from, before }, &mut Counting(0), &[]);
            assert_eq!(refused.map(|_| ()), Err(RingRefusal::Unchanged), "{from} before {before}");
        }
    }

    #[test]
    fn a_second_ring_keeps_its_own_free_slots() {
        let store = store_from_text(TEXT);
        let removed = stepped(&store, Some("a"), RingEdit::Remove { id: "c".to_owned() });
        assert_eq!(shape(&removed, Some("a")), ["snip", "-"]);
        assert_eq!(shape(&removed, None), ["Capture", "lock"]);
        assert!(removed.line_texts().iter().any(|line| line == "slots = 2"));
        let closed = stepped(&removed, Some("a"), RingEdit::Close { slot: 2 });
        assert_eq!(shape(&closed, Some("a")), ["snip"]);
        assert!(closed.line_texts().iter().any(|line| line == "later = kept"));
    }

    #[test]
    fn an_item_moves_into_a_second_ring_and_out_of_it_with_all_its_keys() {
        let text = format!("{TEXT}label = Desk\norigin = import\nlater = 1\n");
        let store = store_from_text(&text);
        let into = RingEdit::Transfer { id: "d".to_owned(), to: Some("a".to_owned()), spot: RingSpot::Free };
        let moved = stepped(&store, None, into);
        assert_eq!(shape(&moved, Some("a")), ["snip", "lock", "lock"]);
        assert_eq!(shape(&moved, None), ["Capture", "-"]);
        for line in ["label = Desk", "origin = import", "later = 1"] {
            assert!(moved.line_texts().iter().any(|held| held == line), "{line}");
        }
        let out = RingEdit::Transfer { id: id_at(&moved, Some("a"), 1), to: None, spot: RingSpot::Slot(1) };
        let back = stepped(&moved, Some("a"), out);
        assert_eq!(shape(&back, None), ["snip", "Capture"], "before the item it was dropped on, using the free slot");
        assert_eq!(shape(&back, Some("a")), ["-", "lock", "lock"]);
        let refused = |parent, id: &str, to: Option<&str>| {
            let edit = RingEdit::Transfer { id: id.to_owned(), to: to.map(str::to_owned), spot: RingSpot::Free };
            ring_edit(&store, parent, edit, &mut Counting(0), &[]).map(|_| ())
        };
        assert_eq!(refused(None, "a", Some("a")), Err(RingRefusal::TooDeep));
        assert_eq!(refused(None, "d", None), Err(RingRefusal::Unchanged));
        assert_eq!(refused(None, "d", Some("d")), Err(RingRefusal::Unchanged), "it opens no ring");
        assert_eq!(refused(None, "gone", Some("a")), Err(RingRefusal::Unchanged));
        let mut full = store;
        let mut ids = Counting(0);
        for _ in 0..5 {
            full = edited(&full, Some("a"), builtin("lock"), &mut ids).0;
        }
        let into = RingEdit::Transfer { id: "d".to_owned(), to: Some("a".to_owned()), spot: RingSpot::Free };
        assert_eq!(ring_edit(&full, None, into, &mut ids, &[]).map(|_| ()), Err(RingRefusal::Full));
    }

    #[test]
    fn a_file_without_a_slot_count_reads_as_up_to_its_last_item() {
        let store = store_from_text("[ring_item.a]\nslot = 4\ntarget = builtin:lock\n");
        assert_eq!(shape(&store, None), ["-", "-", "-", "lock"]);
        let saved = store_from_text("[quick_ring]\nslots = 6\n[ring_item.a]\nslot = 2\ntarget = builtin:lock\n");
        assert_eq!(shape(&saved, None), ["-", "lock", "-", "-", "-", "-"]);
        let bad = store_from_text("[quick_ring]\nslots = 20\n[ring_item.a]\nslot = 2\ntarget = builtin:lock\n");
        assert_eq!(bad.ring().count(None), 2);
    }
}
