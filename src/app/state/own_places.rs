//! Where the buttons of Hexway's own windows stand among a bar's apps. One no
//! drag has moved comes first on a bar, whose overflow takes buttons from the
//! end, so the way back to its window stays there, and last on a dock, which
//! never folds it. Once dragged it keeps its place in the bar's order as any
//! app's button does, for as long as Hexway runs.

// -- Crate Imports --
use super::bar_instance::BarInstance;
use super::own_window_keys::own_window;
use crate::app::windows::grouping::{ListSlot, in_dragged_order};
use crate::config::BarPart;
use crate::ui::WindowSlot;

/// The buttons of `own`, each with its screen, that go on `bar`.
pub(super) fn own_on(own: &[(String, WindowSlot)], bar: &BarInstance) -> Vec<WindowSlot> {
    let here = own.iter().filter(|(screen, _)| screen.eq_ignore_ascii_case(&bar.monitor_device_name));
    here.map(|(_, slot)| slot.clone()).collect()
}

/// Put `slots` in the dragged `order`, and give every key a bar of `part`
/// shows in its place, those of the `own` windows' buttons among them.
pub(super) fn place_own(slots: &mut Vec<ListSlot>, own: &[WindowSlot], order: &[u64], part: BarPart) -> Vec<u64> {
    let (moved, unmoved): (Vec<u64>, Vec<u64>) = own.iter().map(|slot| slot.key).partition(|key| order.contains(key));
    slots.extend(moved.iter().map(|key| ListSlot { key: *key, pin: None, windows: Vec::new() }));
    in_dragged_order(slots, order);
    let mut places: Vec<u64> = slots.iter().map(|slot| slot.key).collect();
    slots.retain(|slot| !moved.contains(&slot.key));
    let at = if part == BarPart::Dock { places.len() } else { 0 };
    places.splice(at..at, unmoved);
    places
}

/// `buttons` in the order of `places`, which names each.
pub(super) fn in_places(buttons: impl Iterator<Item = WindowSlot>, places: &[u64]) -> Vec<WindowSlot> {
    let mut buttons: Vec<WindowSlot> = buttons.collect();
    buttons.sort_by_key(|button| places.iter().position(|key| *key == button.key));
    buttons
}

/// Keep in `order` the own windows' buttons `before` placed and this bar does
/// not show, each after the button it followed: bars that share an order show
/// them on their own screens.
pub(super) fn keep_own_elsewhere(order: &mut Vec<u64>, before: &[u64]) {
    for (at, key) in before.iter().enumerate() {
        if own_window(*key).is_some() && !order.contains(key) {
            let followed = before[..at].iter().rev().find_map(|key| order.iter().position(|kept| kept == key));
            order.insert(followed.map_or(0, |place| place + 1), *key);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{in_places, keep_own_elsewhere, place_own};
    use crate::app::state::own_window_keys::{SETTINGS_SLOT_KEY, snap_editor_slot_key};
    use crate::app::windows::grouping::ListSlot;
    use crate::config::BarPart;
    use crate::ui::WindowSlot;

    const SETTINGS: u64 = SETTINGS_SLOT_KEY;

    fn app(key: u64, pin: Option<usize>) -> ListSlot {
        ListSlot { key, pin, windows: vec![key as isize] }
    }

    fn button(key: u64) -> WindowSlot {
        WindowSlot {
            key,
            icon: None,
            initial: 'A',
            label: String::new(),
            windows: 1,
            active: false,
            front: false,
            pinned: false,
            attention: false,
            watched: false,
            hung: false,
            starting: false,
            children: Vec::new(),
            hive: None,
            hive_tab: None,
            own: false,
            own_logo: None,
            face: None,
            badge: Default::default(),
        }
    }

    /// Two pinned apps, then two that are only open.
    fn apps() -> Vec<ListSlot> {
        vec![app(1, Some(0)), app(2, Some(1)), app(11, None), app(12, None)]
    }

    #[test]
    fn one_no_drag_moved_comes_first_on_a_bar_and_last_on_a_dock() {
        let own = [button(SETTINGS), button(snap_editor_slot_key(3))];
        let keys = own.each_ref().map(|slot| slot.key);
        for order in [&[][..], &[1, 2, 12, 11][..]] {
            let mut slots = apps();
            let whole = place_own(&mut slots, &own, order, BarPart::Whole);
            assert_eq!(whole[..2], keys, "past the overflow's reach");
            assert_eq!(slots.len(), 4, "the apps' own list holds apps alone");
            let dock = place_own(&mut apps(), &own, order, BarPart::Dock);
            assert_eq!(dock[4..], keys);
            assert_eq!(dock[..4], whole[2..]);
        }
    }

    #[test]
    fn a_dragged_one_keeps_its_place_through_every_list_made_after_it() {
        let order = [1, 2, 11, SETTINGS, 12];
        let mut slots = apps();
        slots.push(app(13, None));
        for part in [BarPart::Whole, BarPart::Dock] {
            for _ in 0..2 {
                assert_eq!(place_own(&mut slots, &[button(SETTINGS)], &order, part), [1, 2, 11, SETTINGS, 12, 13]);
            }
        }
        // Closed, it leaves the others as they were; open again, it is back.
        assert_eq!(place_own(&mut slots, &[], &order, BarPart::Dock), [1, 2, 11, 12, 13]);
        assert_eq!(slots.iter().map(|slot| slot.key).collect::<Vec<_>>(), [1, 2, 11, 12, 13]);
    }

    #[test]
    fn the_buttons_stand_in_their_places() {
        let buttons = [SETTINGS, 1, 11, 12].map(button);
        let shown = in_places(buttons.into_iter(), &[1, 11, SETTINGS, 12]);
        assert_eq!(shown.iter().map(|slot| slot.key).collect::<Vec<_>>(), [1, 11, SETTINGS, 12]);
    }

    #[test]
    fn a_drag_on_one_screen_keeps_the_place_of_a_window_on_another() {
        let mut order = vec![2, 1, 12, 11];
        keep_own_elsewhere(&mut order, &[1, 2, 11, SETTINGS, 12, 99]);
        assert_eq!(order, [2, 1, 12, 11, SETTINGS], "after the app it followed, and no other key comes back");
        let mut order = vec![1, 2];
        keep_own_elsewhere(&mut order, &[SETTINGS, 1, 2]);
        assert_eq!(order, [SETTINGS, 1, 2]);
        keep_own_elsewhere(&mut order, &[1, SETTINGS]);
        assert_eq!(order, [SETTINGS, 1, 2], "one shown here stays where it was dropped");
    }
}
