//! The ring's edits, each one step built from the records `settings.ini`
//! holds now. A new item takes the first free slot of its ring; a move
//! writes slots only, swapping with the item it lands on; removing an item
//! removes the items of its second ring.

// -- Crate Imports --
use super::records::{INNER_SLOTS, RING_SLOTS, RingItem};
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
    Remove { id: String },
    Move { id: String, slot: u8 },
}

/// Why a change to a ring is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingRefusal {
    /// It changes nothing: no such item or ring, the slot it is in already,
    /// or a blank name.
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
/// moves.
pub fn ring_edit(
    store: &SettingsStore,
    parent: Option<&str>,
    edit: RingEdit,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Result<(Vec<StoreOperation>, String), RingRefusal> {
    let items = store.ring().ring(parent).ok_or(RingRefusal::Unchanged)?;
    let slots = if parent.is_some() { INNER_SLOTS } else { RING_SLOTS };
    let section = |id: &str| match parent {
        Some(parent) => format!("ring_inner.{parent}.{id}"),
        None => format!("ring_item.{id}"),
    };
    let held = |id: &str| items.iter().find(|item| item.id == id).ok_or(RingRefusal::Unchanged);
    let keys = match edit {
        RingEdit::Add { target, label, target_path } => {
            if target.ends_session() {
                return Err(RingRefusal::EndsSession);
            }
            let mut keys = vec![("target", target.to_text())];
            keys.extend(Some(label.trim()).filter(|label| !label.is_empty()).map(|label| ("label", label.to_owned())));
            keys.extend(target_path.map(|path| ("target_path", path)));
            keys
        }
        RingEdit::AddSecond { name } => {
            if parent.is_some() {
                return Err(RingRefusal::TooDeep);
            }
            let name = name.trim();
            if name.is_empty() {
                return Err(RingRefusal::Unchanged);
            }
            vec![("name", name.to_owned())]
        }
        RingEdit::Remove { id } => {
            held(&id)?;
            let mut operations = Vec::new();
            if parent.is_none() {
                operations.extend(inner_removals(store, &id));
            }
            operations.push(StoreOperation::RemoveRecord { section: section(&id) });
            return Ok((operations, id));
        }
        RingEdit::Move { id, slot } => {
            let from = held(&id)?.slot;
            if slot == from || !(1..=slots).contains(&slot) {
                return Err(RingRefusal::Unchanged);
            }
            let set_slot = |id: &str, slot: u8| StoreOperation::SetKey {
                section: section(id),
                key: "slot".to_owned(),
                value: slot.to_string(),
            };
            let mut operations = vec![set_slot(&id, slot)];
            operations.extend(items.iter().find(|item| item.slot == slot).map(|item| set_slot(&item.id, from)));
            return Ok((operations, id));
        }
    };
    let slot = first_free(items, slots).ok_or(RingRefusal::Full)?;
    let id = IdDrawer::new(source, store.start().span_names(), held_ids).draw();
    Ok((vec![insert(section(&id), slot, keys)], id))
}

/// The first slot of `1..=slots` no item holds.
fn first_free(items: &[RingItem], slots: u8) -> Option<u8> {
    (1..=slots).find(|slot| items.iter().all(|item| item.slot != *slot))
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
    use super::{RingEdit, RingRefusal, ring_edit};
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
}
