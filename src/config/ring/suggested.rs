//! The suggested set: Hexway's own actions, a second ring of captures first.
//! It is written only when the person accepts it, as one step.

// -- Crate Imports --
use super::edits::{RingRefusal, insert};
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, IdSource};

/// The captures of the second ring, clockwise.
const CAPTURES: [&str; 5] = ["snip_region", "snip_window", "snip_screen", "snip_text", "snip_video"];
/// What follows the second ring, clockwise.
const ACTIONS: [&str; 3] = ["lock", "terminal", "pick_colour"];

/// The operations writing the suggested set into an empty ring: the actions
/// `available` on this PC, in the slots from the top, the second ring under
/// `capture_name` and left out when none of its captures is available.
/// Refused when the ring holds an item, or nothing is available.
pub fn suggested_set(
    store: &SettingsStore,
    capture_name: &str,
    available: &dyn Fn(&str) -> bool,
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Result<Vec<StoreOperation>, RingRefusal> {
    if !store.ring().items().is_empty() {
        return Err(RingRefusal::Unchanged);
    }
    let mut ids = IdDrawer::new(source, store.start().span_names(), held_ids);
    let target = |token: &str| vec![("target", format!("builtin:{token}"))];
    let mut operations = Vec::new();
    let mut slot = 1;
    let captures: Vec<&str> = CAPTURES.into_iter().filter(|token| available(token)).collect();
    if !captures.is_empty() {
        let parent = ids.draw();
        let name = vec![("name", capture_name.to_owned())];
        operations.push(insert(format!("ring_item.{parent}"), slot, name));
        for (inner_slot, token) in (1..).zip(captures) {
            let section = format!("ring_inner.{parent}.{}", ids.draw());
            operations.push(insert(section, inner_slot, target(token)));
        }
        slot += 1;
    }
    for token in ACTIONS.into_iter().filter(|token| available(token)) {
        operations.push(insert(format!("ring_item.{}", ids.draw()), slot, target(token)));
        slot += 1;
    }
    if operations.is_empty() {
        return Err(RingRefusal::Unchanged);
    }
    Ok(operations)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ACTIONS, CAPTURES, suggested_set};
    use crate::config::ring::{RingContent, RingRefusal, RingTarget};
    use crate::config::start::{IdSource, TileTarget};
    use crate::config::{History, Step, StepDirection, plan_step, store_from_text};

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    #[test]
    fn the_set_is_one_step_that_one_undo_takes_back() {
        let store = store_from_text("[look]\nform = docked\n");
        let operations = suggested_set(&store, "Capture", &|_| true, &mut Counting(0), &[]).expect("a set");
        let (after, changes) = store.with_operations(&operations).expect("applies");
        let items = after.ring().items();
        assert_eq!(items.iter().map(|item| item.slot).collect::<Vec<_>>(), [1, 2, 3, 4]);
        let RingContent::Second { name, items: inner } = &items[0].content else {
            panic!("a second ring");
        };
        assert_eq!((name.as_str(), inner.len()), ("Capture", CAPTURES.len()));
        let mut history = History::new();
        history.record(Step { label: String::new(), changes });
        let step = history.take_undo().expect("one step");
        let plan = plan_step(&step, &after, StepDirection::Undo);
        let back = after.with_operations(&plan.operations).expect("applies").0;
        assert_eq!((plan.skipped, back.ring().items().len()), (0, 0));
        assert!(!history.can_undo());
        assert!(!back.line_texts().iter().any(|line| line.starts_with("[ring_")));
    }

    #[test]
    fn only_what_this_pc_has_is_written_and_a_held_ring_is_left_alone() {
        let store = store_from_text("");
        let only_lock = |token: &str| token == ACTIONS[0];
        let operations = suggested_set(&store, "Capture", &only_lock, &mut Counting(0), &[]).expect("a set");
        let after = store.with_operations(&operations).expect("applies").0;
        let [item] = after.ring().items() else {
            panic!("one item");
        };
        let lock = RingTarget::Tile(TileTarget::Builtin("lock".to_owned()));
        assert!(matches!(&item.content, RingContent::Pick(pick) if pick.target == Some(lock.clone())));
        let again = suggested_set(&after, "Capture", &|_| true, &mut Counting(9), &[]);
        assert_eq!(again.map(|_| ()), Err(RingRefusal::Unchanged));
        let none = suggested_set(&store, "Capture", &|_| false, &mut Counting(0), &[]);
        assert_eq!(none.map(|_| ()), Err(RingRefusal::Unchanged));
    }
}
