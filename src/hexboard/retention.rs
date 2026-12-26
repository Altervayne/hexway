//! What the limits remove: unpinned items past the age, then past the count,
//! then past the total size, the longest unused first. Pinned items are never
//! removed, and pins have limits of their own. Many items that only a lowered
//! limit removes wait for the person to agree; ordinary expiry never asks.

// -- Crate Imports --
use super::item::Item;

pub const PINNED_ITEMS: usize = 100;
pub const PINNED_BYTES: u64 = 128 * 1024 * 1024;
/// The most items a plan removes without asking.
pub const REMOVALS_UNASKED: usize = 20;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// The limits of the unpinned items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_items: u32,
    /// 0 keeps items whatever their age.
    pub max_age_days: u32,
    pub max_total_bytes: u64,
}

/// The limits a question is about: each alone removes more than the limits in
/// force do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AskedLimits {
    pub items: bool,
    pub age: bool,
    pub total: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The ids to remove now, longest unused first.
    pub removals: Vec<u64>,
    /// How many more items go once the person agrees; 0 when none wait.
    pub held: usize,
    /// The limits that ask, while some wait.
    pub asked: AskedLimits,
    /// The limits in force once `removals` are gone, the next plan's `applied`.
    pub applied: Limits,
}

/// What `limits` remove from `items`. What the limits in force so far,
/// `applied`, would remove too goes unasked, however many; when lower limits
/// add more than a few to that, those wait and `applied` stay in force. `now`
/// is `None` while the clock is not trusted, and no item is then removed for
/// its age.
pub fn plan_retention<Held: AsRef<Item>>(items: &[Held], limits: Limits, applied: Limits, now: Option<u64>) -> Plan {
    let mut unpinned: Vec<&Item> = items.iter().map(AsRef::as_ref).filter(|item| !item.pinned).collect();
    // The list runs newest first, so among equal times the later goes first.
    unpinned.reverse();
    unpinned.sort_by_key(|item| item.used);

    let wanted = past(&unpinned, limits, now);
    let before = past(&unpinned, applied, now);
    let usual = wanted.min(before);
    let held = if wanted - usual > REMOVALS_UNASKED { wanted - usual } else { 0 };
    // An age not judged now is judged against the one before, once it can be.
    let max_age_days = if now.is_some() { limits.max_age_days } else { applied.max_age_days };
    Plan {
        removals: unpinned[..wanted - held].iter().map(|item| item.id).collect(),
        held,
        asked: if held > 0 { asked(|limits| past(&unpinned, limits, now) > before, limits, applied) } else { AskedLimits::default() },
        applied: if held > 0 { applied } else { Limits { max_age_days, ..limits } },
    }
}

/// Which of `limits` alone, beside the others `applied`, `removes` more. What
/// all of them remove is what one of them does, so there is one.
fn asked(removes: impl Fn(Limits) -> bool, limits: Limits, applied: Limits) -> AskedLimits {
    AskedLimits {
        items: removes(Limits { max_items: limits.max_items, ..applied }),
        age: removes(Limits { max_age_days: limits.max_age_days, ..applied }),
        total: removes(Limits { max_total_bytes: limits.max_total_bytes, ..applied }),
    }
}

/// How many of `unpinned`, longest unused first, `limits` remove.
fn past(unpinned: &[&Item], limits: Limits, now: Option<u64>) -> usize {
    let age = u64::from(limits.max_age_days) * DAY_MS;
    let aged = now
        .filter(|_| age > 0)
        .map_or(0, |now| unpinned.partition_point(|item| now.saturating_sub(item.used) > age));
    let mut removed = aged.max(unpinned.len().saturating_sub(limits.max_items as usize));
    let mut total = unpinned[removed..].iter().fold(0u64, |total, item| total.saturating_add(item.bytes));
    while total > limits.max_total_bytes && removed < unpinned.len() {
        total = total.saturating_sub(unpinned[removed].bytes);
        removed += 1;
    }
    removed
}

/// Why an item cannot be pinned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinRefused {
    TooMany,
    TooLarge,
}

/// Whether `item`, not pinned yet, can be pinned beside those of `items`.
pub fn check_pin<Held: AsRef<Item>>(items: &[Held], item: &Item) -> Result<(), PinRefused> {
    let pinned = || items.iter().map(AsRef::as_ref).filter(|held| held.pinned && held.id != item.id);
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
    use super::{AskedLimits, DAY_MS, Limits, PINNED_BYTES, PinRefused, check_pin, plan_retention};
    use crate::hexboard::item::{Item, sample};

    const NOW: u64 = 100 * DAY_MS;
    const OPEN: Limits = Limits { max_items: 1000, max_age_days: 0, max_total_bytes: u64::MAX };

    /// What `limits` in force all along remove at `now`.
    fn removed(items: &[Item], limits: Limits, now: u64) -> Vec<u64> {
        plan_retention(items, limits, limits, Some(now)).removals
    }

    /// Items 1 to `count`, newest first, item `n` unused for `n` days.
    fn daily(count: u64) -> Vec<Item> {
        (1..=count).map(|day| sample(day, NOW - day * DAY_MS)).collect()
    }

    #[test]
    fn each_limit_removes_the_longest_unused() {
        let items = daily(5);
        assert!(removed(&items, OPEN, NOW).is_empty());
        let age = Limits { max_age_days: 3, ..OPEN };
        assert_eq!(removed(&items, age, NOW), [5, 4]);
        assert_eq!(removed(&items, Limits { max_items: 2, ..OPEN }, NOW), [5, 4, 3]);
        assert_eq!(removed(&items, Limits { max_total_bytes: 4, ..OPEN }, NOW), [5]);
    }

    #[test]
    fn age_applies_first_then_count_then_size() {
        let mut items = daily(6);
        items[0].bytes = 10;
        items[1].bytes = 10;
        let limits = Limits { max_items: 4, max_age_days: 5, max_total_bytes: 12 };
        // Six goes by age, five by count, then four, three and two by size.
        assert_eq!(removed(&items, limits, NOW), [6, 5, 4, 3, 2]);
    }

    #[test]
    fn pinned_items_are_never_removed_nor_counted() {
        let mut items = daily(3);
        items[2].pinned = true;
        items[2].bytes = 1000;
        let limits = Limits { max_items: 1, max_age_days: 1, max_total_bytes: 1 };
        assert_eq!(removed(&items, limits, NOW), [2]);
    }

    #[test]
    fn ordinary_expiry_never_waits_however_many_go() {
        let items = daily(60);
        let age = Limits { max_age_days: 30, ..OPEN };
        let plan = plan_retention(&items, age, age, Some(NOW));
        assert_eq!((plan.removals.len(), plan.held, plan.applied), (30, 0, age));
        let raised = Limits { max_age_days: 35, ..OPEN };
        let plan = plan_retention(&items, raised, age, Some(NOW));
        assert_eq!((plan.removals.len(), plan.held, plan.applied), (25, 0, raised));
    }

    #[test]
    fn more_than_twenty_that_only_a_lowered_limit_removes_wait_and_the_rest_go() {
        let items = daily(60);
        let applied = Limits { max_age_days: 50, ..OPEN };
        let lower = |max_items| {
            let limits = Limits { max_items, ..applied };
            let plan = plan_retention(&items, limits, applied, Some(NOW));
            (plan.removals.len(), plan.held, plan.applied == limits)
        };
        assert_eq!(lower(30), (30, 0, true), "twenty more are few");
        assert_eq!(lower(29), (10, 21, false), "ten are past the age in force");
    }

    #[test]
    fn a_question_is_about_the_limits_that_remove_more_by_themselves() {
        let items = daily(60);
        let applied = Limits { max_age_days: 90, ..OPEN };
        let asked = |limits: Limits| plan_retention(&items, limits, applied, Some(NOW)).asked;
        let none = AskedLimits::default();
        assert_eq!(asked(Limits { max_items: 10, max_age_days: 80, ..applied }), AskedLimits { items: true, ..none });
        assert_eq!(asked(Limits { max_items: 900, max_age_days: 5, ..applied }), AskedLimits { age: true, ..none });
        assert_eq!(asked(Limits { max_items: 50, max_total_bytes: 10, ..applied }), AskedLimits { items: true, total: true, ..none });
        assert_eq!(asked(Limits { max_items: 50, ..applied }), none, "few go unasked");
    }

    #[test]
    fn an_untrusted_clock_removes_nothing_for_its_age_and_leaves_that_limit_unjudged() {
        let items = daily(60);
        let applied = Limits { max_age_days: 90, ..OPEN };
        let lowered = Limits { max_age_days: 1, max_items: 55, ..OPEN };
        let plan = plan_retention(&items, lowered, applied, None);
        assert_eq!((plan.removals.len(), plan.held), (5, 0));
        assert_eq!(plan.applied, Limits { max_items: 55, ..applied });
        let judged = plan_retention(&items[..55], lowered, plan.applied, Some(NOW));
        assert_eq!((judged.removals.len(), judged.held), (0, 54));
        let zero = Limits { max_age_days: 0, ..OPEN };
        assert!(removed(&items, zero, NOW + 1000 * DAY_MS).is_empty());
    }

    #[test]
    fn a_pin_past_either_cap_is_refused() {
        let new = sample(500, 0);
        let mut items = daily(100);
        items.iter_mut().for_each(|item| item.pinned = true);
        assert_eq!(check_pin(&items, &new), Err(PinRefused::TooMany));
        assert_eq!(check_pin(&items[1..], &new), Ok(()));
        let large = Item { bytes: PINNED_BYTES, ..new };
        assert_eq!(check_pin::<Item>(&[], &large), Ok(()));
        assert_eq!(check_pin(&items[..1], &large), Err(PinRefused::TooLarge));
    }
}
