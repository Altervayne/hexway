//! A ring as the places it has while an edit changes it: one per slot, each
//! holding an item or free, and the operations that write what changed. Free
//! slots after the last item are kept by writing the ring's slot count.

// -- Crate Imports --
use super::keys::{KEY_RING_SLOTS, SECTION_QUICK_RING};
use super::records::{INNER_SLOTS, RING_SLOTS, RingItem, RingRecords, ring_record};
use crate::config::settings::StoreOperation;

/// The first ring, or the second ring `parent` opens.
pub(super) struct Slots<'a> {
    parent: Option<&'a str>,
    /// The items as the file holds them.
    pub(super) items: &'a [RingItem],
    /// The id held by each slot, from slot 1.
    places: Vec<Option<String>>,
    saved: u8,
}

impl<'a> Slots<'a> {
    pub(super) fn of(ring: &'a RingRecords, parent: Option<&'a str>) -> Option<Slots<'a>> {
        let items = ring.ring(parent)?;
        let mut places = vec![None; usize::from(ring.count(parent))];
        for item in items {
            places[usize::from(item.slot) - 1] = Some(item.id.clone());
        }
        Some(Slots { parent, items, places, saved: ring.saved(parent) })
    }

    /// How many slots this ring can have.
    pub(super) fn most(&self) -> u8 {
        if self.parent.is_some() { INNER_SLOTS } else { RING_SLOTS }
    }

    pub(super) fn count(&self) -> u8 {
        self.places.len() as u8
    }

    /// Whether `slot`, from 1, is one of this ring's and free.
    pub(super) fn is_free(&self, slot: u8) -> bool {
        slot.checked_sub(1).and_then(|index| self.places.get(usize::from(index))) == Some(&None)
    }

    /// The id in `slot`, from 1.
    pub(super) fn held(&self, slot: u8) -> Option<&str> {
        self.places.get(usize::from(slot.checked_sub(1)?))?.as_deref()
    }

    /// The slot of the item `id`, from 1.
    pub(super) fn slot_of(&self, id: &str) -> Option<u8> {
        self.places.iter().position(|place| place.as_deref() == Some(id)).map(|index| index as u8 + 1)
    }

    /// The first free slot, which is one past the last when all are taken and
    /// the ring can grow.
    pub(super) fn first_free(&self) -> Option<u8> {
        let free = self.places.iter().position(Option::is_none).unwrap_or(self.places.len()) as u8 + 1;
        (free <= self.most()).then_some(free)
    }

    /// Put `id`, or nothing, in `slot`, lengthening the ring to reach it.
    pub(super) fn set(&mut self, slot: u8, id: Option<String>) {
        let index = usize::from(slot - 1);
        self.places.resize(self.places.len().max(index + 1), None);
        self.places[index] = id;
    }

    /// Exchange what two slots hold, lengthening the ring to reach them.
    pub(super) fn swap(&mut self, first: u8, second: u8) {
        let length = usize::from(first.max(second));
        self.places.resize(self.places.len().max(length), None);
        self.places.swap(usize::from(first - 1), usize::from(second - 1));
    }

    /// Put `id` just before slot `before`: the free slot nearest to there is
    /// used up first, then the ring grows. Says the slot taken, or `None`
    /// with no slot left.
    pub(super) fn insert(&mut self, before: u8, id: String) -> Option<u8> {
        let mut gap = usize::from(before.saturating_sub(1)).min(self.places.len());
        // Twice the distance from the gap to a slot's middle.
        let far = |index: usize| (2 * index + 1).abs_diff(2 * gap);
        let free = (0..self.places.len()).filter(|&index| self.places[index].is_none()).min_by_key(|&index| far(index));
        match free {
            Some(free) => {
                self.places.remove(free);
                gap -= usize::from(free < gap);
            }
            None if self.places.len() >= usize::from(self.most()) => return None,
            None => {}
        }
        self.places.insert(gap, Some(id));
        Some(gap as u8 + 1)
    }

    /// Move what `from` holds, an item or nothing, to just before slot
    /// `before`; the slots between shift along. `false` when that is where it
    /// is.
    pub(super) fn shift(&mut self, from: u8, before: u8) -> bool {
        let length = self.places.len();
        let (from, before) = (usize::from(from), usize::from(before));
        if from == 0 || from > length || before == 0 || before > length + 1 {
            return false;
        }
        let at = if before > from { before - 2 } else { before - 1 };
        if at == from - 1 {
            return false;
        }
        let place = self.places.remove(from - 1);
        self.places.insert(at, place);
        true
    }

    /// Take the free slot `slot` out of the ring; `false` when it is not one.
    pub(super) fn close(&mut self, slot: u8) -> bool {
        let free = self.is_free(slot);
        if free {
            self.places.remove(usize::from(slot - 1));
        }
        free
    }

    /// The writes that give the file this ring: the slot of each item that
    /// has another one now, and the slot count where free slots end the ring.
    pub(super) fn written(&self) -> Vec<StoreOperation> {
        let set = |section: String, key: &str, value: u8| StoreOperation::SetKey {
            section,
            key: key.to_owned(),
            value: value.to_string(),
        };
        let mut operations: Vec<StoreOperation> = self
            .items
            .iter()
            .filter_map(|item| {
                let slot = self.slot_of(&item.id).filter(|slot| *slot != item.slot)?;
                Some(set(ring_record(self.parent, &item.id), "slot", slot))
            })
            .collect();
        let last = self.places.iter().rposition(Option::is_some).map(|index| index + 1);
        let kept = last.filter(|last| *last < self.places.len()).map_or(0, |_| self.count());
        if kept != self.saved {
            let section = match self.parent {
                Some(parent) => ring_record(None, parent),
                None => SECTION_QUICK_RING.to_owned(),
            };
            operations.push(match kept {
                0 => StoreOperation::RemoveKey { section, key: KEY_RING_SLOTS.to_owned() },
                slots => set(section, KEY_RING_SLOTS, slots),
            });
        }
        operations
    }
}
