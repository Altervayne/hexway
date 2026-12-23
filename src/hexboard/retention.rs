//! What the limits remove: unpinned items past the age, then past the count,
//! then past the total size, the longest unused first. Pinned items are never
//! removed, and pins have limits of their own. A plan removing many items is
//! held for the person to confirm.

// -- Crate Imports --
use super::item::Item;

pub const PINNED_ITEMS: usize = 100;
pub const PINNED_BYTES: u64 = 128 * 1024 * 1024;
/// The most items a plan removes without asking.
pub const REMOVALS_UNASKED: usize = 20;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// The limits of the unpinned items.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_items: u32,
    /// 0 keeps items whatever their age.
    pub max_age_days: u32,
    pub max_total_bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The ids to remove, longest unused first.
    pub removals: Vec<u64>,
    /// Whether the person confirms before anything is removed.
    pub held: bool,
}

/// What `limits` remove from `items` at `now`. A `now` before the newest use
/// means the clock was set back, and no item is removed for its age.
pub fn plan_retention(items: &[Item], limits: Limits, now: u64) -> Plan {
    let mut unpinned: Vec<&Item> = items.iter().filter(|item| !item.pinned).collect();
    // The list runs newest first, so among equal times the later goes first.
    unpinned.reverse();
    unpinned.sort_by_key(|item| item.used);

    let clock_set_back = items.iter().any(|item| item.used > now);
    let age = u64::from(limits.max_age_days) * DAY_MS;
    let aged = if age == 0 || clock_set_back {
        0
    } else {
        unpinned.partition_point(|item| now.saturating_sub(item.used) > age)
    };
    let mut removed = aged.max(unpinned.len().saturating_sub(limits.max_items as usize));
    let mut total = unpinned[removed..].iter().fold(0u64, |total, item| total.saturating_add(item.bytes));
    while total > limits.max_total_bytes && removed < unpinned.len() {
        total = total.saturating_sub(unpinned[removed].bytes);
        removed += 1;
    }
    Plan {
        removals: unpinned[..removed].iter().map(|item| item.id).collect(),
        held: removed > REMOVALS_UNASKED,
    }
}

/// Why an item cannot be pinned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinRefused {
    TooMany,
    TooLarge,
}

/// Whether `item`, not pinned yet, can be pinned beside those of `items`.
pub fn check_pin(items: &[Item], item: &Item) -> Result<(), PinRefused> {
    let pinned = || items.iter().filter(|held| held.pinned && held.id != item.id);
    if pinned().count() >= PINNED_ITEMS {
        return Err(PinRefused::TooMany);
    }
    let total = pinned().fold(item.bytes, |total, held| total.saturating_add(held.bytes));
    if total > PINNED_BYTES {
        return Err(PinRefused::TooLarge);
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DAY_MS, Limits, PINNED_BYTES, PinRefused, check_pin, plan_retention};
    use crate::hexboard::item::{Item, sample};

    const NOW: u64 = 100 * DAY_MS;
    const OPEN: Limits = Limits { max_items: 1000, max_age_days: 0, max_total_bytes: u64::MAX };

    /// Items 1 to `count`, newest first, item `n` unused for `n` days.
    fn daily(count: u64) -> Vec<Item> {
        (1..=count).map(|day| sample(day, NOW - day * DAY_MS)).collect()
    }

    #[test]
    fn each_limit_removes_the_longest_unused() {
        let items = daily(5);
        assert!(plan_retention(&items, OPEN, NOW).removals.is_empty());
        let age = Limits { max_age_days: 3, ..OPEN };
        assert_eq!(plan_retention(&items, age, NOW).removals, [5, 4]);
        assert_eq!(plan_retention(&items, Limits { max_items: 2, ..OPEN }, NOW).removals, [5, 4, 3]);
        assert_eq!(plan_retention(&items, Limits { max_total_bytes: 4, ..OPEN }, NOW).removals, [5]);
    }

    #[test]
    fn age_applies_first_then_count_then_size() {
        let mut items = daily(6);
        items[0].bytes = 10;
        items[1].bytes = 10;
        let limits = Limits { max_items: 4, max_age_days: 5, max_total_bytes: 12 };
        // Six goes by age, five by count, then four, three and two by size.
        assert_eq!(plan_retention(&items, limits, NOW).removals, [6, 5, 4, 3, 2]);
    }

    #[test]
    fn pinned_items_are_never_removed_nor_counted() {
        let mut items = daily(3);
        items[2].pinned = true;
        items[2].bytes = 1000;
        let limits = Limits { max_items: 1, max_age_days: 1, max_total_bytes: 1 };
        assert_eq!(plan_retention(&items, limits, NOW).removals, [2]);
    }

    #[test]
    fn a_plan_of_more_than_twenty_is_held() {
        let items = daily(30);
        let keep = |max_items| plan_retention(&items, Limits { max_items, ..OPEN }, NOW);
        assert_eq!((keep(10).removals.len(), keep(10).held), (20, false));
        assert_eq!((keep(9).removals.len(), keep(9).held), (21, true));
    }

    #[test]
    fn a_clock_set_back_skips_the_age_limit_only() {
        let items = daily(5);
        let limits = Limits { max_items: 4, max_age_days: 1, max_total_bytes: u64::MAX };
        assert_eq!(plan_retention(&items, limits, NOW - 2 * DAY_MS).removals, [5]);
        let zero = Limits { max_age_days: 0, ..limits };
        assert_eq!(plan_retention(&items, zero, NOW + 1000 * DAY_MS).removals, [5]);
    }

    #[test]
    fn a_pin_past_either_cap_is_refused() {
        let new = sample(500, 0);
        let mut items = daily(100);
        items.iter_mut().for_each(|item| item.pinned = true);
        assert_eq!(check_pin(&items, &new), Err(PinRefused::TooMany));
        assert_eq!(check_pin(&items[1..], &new), Ok(()));
        let large = Item { bytes: PINNED_BYTES, ..new };
        assert_eq!(check_pin(&[], &large), Ok(()));
        assert_eq!(check_pin(&items[..1], &large), Err(PinRefused::TooLarge));
    }
}
