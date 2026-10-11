//! What an open window list surface does when the windows change, apart from
//! any window: a picker rebuilds its rows from the slot it shows (the button
//! it opened from, or the app it was opened for from the overflow list) and
//! closes when that slot has no window left; the overflow list follows the
//! bar; a menu checks the windows it showed; a pin's name tip stays while its
//! pin still has no window, and goes once it has one; a hive's card rebuilds
//! its rows while the hive is there, and a hive's form stays as it is.

// -- Crate Imports --
use crate::ui::{FlyoutKind, WindowButtonHit};

/// What a slot holds, as a refresh needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct SlotState {
    pub(in crate::app) windows: usize,
    pub(in crate::app) pinned: bool,
}

/// What the refresh does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Refresh {
    /// Rebuild a picker's rows from the slot with this key.
    PickerRows(u64),
    OverflowRows,
    /// Check that the menu's slot still has the windows it showed.
    CheckMenu(u64),
    /// Rebuild the card of the hive whose button has this key.
    CardRows(u64),
    /// Leave the surface as it is.
    Keep,
    Close,
}

/// What the refresh does for a surface of `kind` opened from `hit`, showing
/// the slot `shown` when it was opened for one from elsewhere; `slot_state`
/// says what a slot holds now, `None` when the bar no longer shows it.
pub(in crate::app) fn refresh_of(
    kind: FlyoutKind,
    hit: WindowButtonHit,
    shown: Option<u64>,
    slot_state: impl Fn(u64) -> Option<SlotState>,
) -> Refresh {
    let opened_from = match hit {
        WindowButtonHit::Slot(key)
        | WindowButtonHit::Child { slot: key, .. }
        | WindowButtonHit::NewWindow(key)
        | WindowButtonHit::Expand(key)
        | WindowButtonHit::ClosedMember { hive: key, .. } => Some(key),
        WindowButtonHit::Overflow => None,
    };
    let state = |key: Option<u64>| key.and_then(|key| slot_state(key).map(|state| (key, state)));
    match kind {
        FlyoutKind::Picker => match state(shown.or(opened_from)) {
            Some((key, slot)) if slot.windows > 0 => Refresh::PickerRows(key),
            _ => Refresh::Close,
        },
        FlyoutKind::Overflow => Refresh::OverflowRows,
        FlyoutKind::Menu => match state(opened_from) {
            Some((key, _)) => Refresh::CheckMenu(key),
            None => Refresh::Close,
        },
        FlyoutKind::Tip => match state(opened_from) {
            Some((_, slot)) if slot.pinned && slot.windows == 0 => Refresh::Keep,
            _ => Refresh::Close,
        },
        FlyoutKind::HiveCard => match state(opened_from) {
            Some((key, _)) => Refresh::CardRows(key),
            None => Refresh::Close,
        },
        FlyoutKind::Capture | FlyoutKind::Naming | FlyoutKind::BarMenu => Refresh::Keep,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Refresh, SlotState, refresh_of};
    use crate::ui::{FlyoutKind, WindowButtonHit};

    fn state(windows: usize, pinned: bool) -> Option<SlotState> {
        Some(SlotState { windows, pinned })
    }

    #[test]
    fn a_picker_from_the_overflow_list_rebuilds_from_the_app_it_shows() {
        let slots = |key: u64| {
            (key == 7).then_some(SlotState {
                windows: 2,
                pinned: false,
            })
        };
        assert_eq!(
            refresh_of(
                FlyoutKind::Picker,
                WindowButtonHit::Overflow,
                Some(7),
                slots
            ),
            Refresh::PickerRows(7)
        );
        assert_eq!(
            refresh_of(FlyoutKind::Picker, WindowButtonHit::Overflow, None, slots),
            Refresh::Close
        );
        let emptied = |_: u64| state(0, false);
        assert_eq!(
            refresh_of(
                FlyoutKind::Picker,
                WindowButtonHit::Overflow,
                Some(7),
                emptied
            ),
            Refresh::Close,
            "its last window closed"
        );
    }

    #[test]
    fn a_tip_stays_while_its_pin_has_no_window_and_goes_once_it_has_one() {
        let hit = WindowButtonHit::Slot(3);
        assert_eq!(
            refresh_of(FlyoutKind::Tip, hit, None, |_| state(0, true)),
            Refresh::Keep
        );
        assert_eq!(
            refresh_of(FlyoutKind::Tip, hit, None, |_| state(1, true)),
            Refresh::Close
        );
        assert_eq!(
            refresh_of(FlyoutKind::Tip, hit, None, |_| None),
            Refresh::Close
        );
    }

    #[test]
    fn a_picker_from_its_button_a_menu_and_the_overflow_list_follow_their_bar() {
        let hit = WindowButtonHit::Slot(3);
        assert_eq!(
            refresh_of(FlyoutKind::Picker, hit, None, |_| state(2, false)),
            Refresh::PickerRows(3)
        );
        assert_eq!(
            refresh_of(FlyoutKind::Menu, hit, None, |_| state(2, false)),
            Refresh::CheckMenu(3)
        );
        assert_eq!(
            refresh_of(FlyoutKind::Menu, hit, None, |_| None),
            Refresh::Close
        );
        assert_eq!(
            refresh_of(
                FlyoutKind::Overflow,
                WindowButtonHit::Overflow,
                None,
                |_| None
            ),
            Refresh::OverflowRows
        );
    }
    #[test]
    fn a_hive_form_stays_open_and_its_card_rebuilds_while_the_hive_is_there() {
        let hit = WindowButtonHit::Slot(3);
        for kind in [FlyoutKind::Capture, FlyoutKind::Naming] {
            assert_eq!(
                refresh_of(kind, hit, None, |_| None),
                Refresh::Keep,
                "a window changing never closes a form being filled in"
            );
        }
        assert_eq!(
            refresh_of(FlyoutKind::HiveCard, hit, None, |_| state(0, false)),
            Refresh::CardRows(3)
        );
        assert_eq!(
            refresh_of(FlyoutKind::HiveCard, hit, None, |_| None),
            Refresh::Close,
            "the hive was deleted"
        );
    }
}
