//! What an open window list surface does when the windows change, apart from
//! any window: a picker rebuilds its rows from the slot it shows (the button
//! it opened from, or the app it was opened for from the overflow list) and
//! closes when that slot has no window left; a picker choosing a hive
//! member's window follows the windows it offers, never the hive's button,
//! which is no slot of windows; the overflow list follows the bar; a menu
//! checks the windows it showed; a tip stays only while the button it opened
//! on is a pin with no window; a hive's card rebuilds its rows while the hive
//! is there, and a hive's form stays as it is.

// -- Crate Imports --
use crate::ui::{FlyoutKind, FlyoutRow, WindowButtonHit};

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
    /// Keep the windows a member's pick offers that are still open; close
    /// once none is.
    PickRows,
    OverflowRows,
    /// Check that the menu's slot still has the windows it showed.
    CheckMenu(u64),
    /// Rebuild the card of the hive whose button has this key.
    CardRows(u64),
    /// The menu of the window a top bar names follows that window.
    AppMenu,
    /// Leave the surface as it is.
    Keep,
    Close,
}

/// What the refresh does for a surface of `kind` opened from `hit`, showing
/// the slot `shown` when it was opened for one from elsewhere, or `picking`
/// a hive member's window; `slot_state` says what a slot holds now, `None`
/// when the bar no longer shows it.
pub(in crate::app) fn refresh_of(
    kind: FlyoutKind,
    hit: WindowButtonHit,
    (shown, picking): (Option<u64>, bool),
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
        FlyoutKind::Picker if picking => Refresh::PickRows,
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
        FlyoutKind::AppMenu => Refresh::AppMenu,
        FlyoutKind::Capture | FlyoutKind::Naming | FlyoutKind::BarMenu | FlyoutKind::QuickLink => Refresh::Keep,
    }
}

/// Whether a surface of `kind` rebuilds its rows from the windows when they
/// change, `picking` a hive member's window or not, so a window's redrawn
/// icon reaches its rows. A member's pick only drops closed windows, and a
/// form or a tip keeps its rows as they are.
pub(in crate::app) fn rebuilds_rows(kind: FlyoutKind, picking: bool) -> bool {
    matches!((kind, picking), (FlyoutKind::Picker, false) | (FlyoutKind::HiveCard, _))
}

/// A member's pick's `rows` without the windows that are no longer open, by
/// `is_open` on a window's handle bits; `None` while every one still is.
pub(in crate::app) fn still_open_rows(
    rows: &[FlyoutRow],
    is_open: impl Fn(isize) -> bool,
) -> Option<Vec<FlyoutRow>> {
    let open = |row: &&FlyoutRow| match row {
        FlyoutRow::Window { id, .. } => is_open(*id as isize),
        _ => true,
    };
    let kept: Vec<FlyoutRow> = rows.iter().filter(open).cloned().collect();
    (kept.len() != rows.len()).then_some(kept)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Refresh, SlotState, rebuilds_rows, refresh_of, still_open_rows};
    use crate::ui::{FlyoutKind, FlyoutRow, WindowButtonHit};

    #[test]
    fn only_the_surfaces_that_rebuild_their_rows_count_a_redrawn_window_icon() {
        let hit = WindowButtonHit::Slot(3);
        let slot = |_: u64| Some(SlotState { windows: 2, pinned: false });
        let kinds = [
            FlyoutKind::Picker,
            FlyoutKind::Overflow,
            FlyoutKind::Menu,
            FlyoutKind::Tip,
            FlyoutKind::HiveCard,
            FlyoutKind::Capture,
            FlyoutKind::Naming,
            FlyoutKind::BarMenu,
            FlyoutKind::AppMenu,
            FlyoutKind::QuickLink,
        ];
        for kind in kinds {
            for picking in [false, true] {
                let refresh = refresh_of(kind, hit, (None, picking), slot);
                let rebuilt = matches!(refresh, Refresh::PickerRows(_) | Refresh::CardRows(_));
                assert_eq!(rebuilds_rows(kind, picking), rebuilt, "{kind:?}, picking {picking}");
            }
        }
        assert!(rebuilds_rows(FlyoutKind::Picker, false), "a picker's cards or list");
        assert!(rebuilds_rows(FlyoutKind::HiveCard, false), "a hive's card");
        assert!(!rebuilds_rows(FlyoutKind::Picker, true), "a member's pick keeps its rows");
        assert!(!rebuilds_rows(FlyoutKind::Capture, false), "the capture panel keeps its rows");
    }

    fn window(id: u64) -> FlyoutRow {
        FlyoutRow::Window {
            id,
            own_icon: None,
            icon: None,
            initial: 'A',
            title: format!("Window {id}"),
            active: false,
            hung: false,
            closable: false,
            badge: Default::default(),
            card: Default::default(),
        }
    }

    #[test]
    fn a_member_s_pick_drops_the_windows_that_closed_and_empties_once_all_have() {
        let rows = [window(1), window(2)];
        assert_eq!(still_open_rows(&rows, |_| true), None, "nothing to redraw");
        assert_eq!(still_open_rows(&rows, |bits| bits == 2), Some(vec![window(2)]));
        assert_eq!(still_open_rows(&rows, |_| false), Some(Vec::new()), "the pick closes");
    }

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
                (Some(7), false),
                slots
            ),
            Refresh::PickerRows(7)
        );
        assert_eq!(
            refresh_of(FlyoutKind::Picker, WindowButtonHit::Overflow, (None, false), slots),
            Refresh::Close
        );
        let emptied = |_: u64| state(0, false);
        assert_eq!(
            refresh_of(
                FlyoutKind::Picker,
                WindowButtonHit::Overflow,
                (Some(7), false),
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
            refresh_of(FlyoutKind::Tip, hit, (None, false), |_| state(0, true)),
            Refresh::Keep
        );
        assert_eq!(
            refresh_of(FlyoutKind::Tip, hit, (None, false), |_| state(1, true)),
            Refresh::Close
        );
        assert_eq!(
            refresh_of(FlyoutKind::Tip, hit, (None, false), |_| None),
            Refresh::Close
        );
    }

    #[test]
    fn a_picker_from_its_button_a_menu_and_the_overflow_list_follow_their_bar() {
        let hit = WindowButtonHit::Slot(3);
        assert_eq!(
            refresh_of(FlyoutKind::Picker, hit, (None, false), |_| state(2, false)),
            Refresh::PickerRows(3)
        );
        assert_eq!(
            refresh_of(FlyoutKind::Menu, hit, (None, false), |_| state(2, false)),
            Refresh::CheckMenu(3)
        );
        assert_eq!(
            refresh_of(FlyoutKind::Menu, hit, (None, false), |_| None),
            Refresh::Close
        );
        assert_eq!(
            refresh_of(
                FlyoutKind::Overflow,
                WindowButtonHit::Overflow,
                (None, false),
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
                refresh_of(kind, hit, (None, false), |_| None),
                Refresh::Keep,
                "a window changing never closes a form being filled in"
            );
        }
        assert_eq!(
            refresh_of(FlyoutKind::HiveCard, hit, (None, false), |_| state(0, false)),
            Refresh::CardRows(3)
        );
        assert_eq!(
            refresh_of(FlyoutKind::HiveCard, hit, (None, false), |_| None),
            Refresh::Close,
            "the hive was deleted"
        );
    }

    #[test]
    fn a_member_s_pick_opened_on_its_hive_s_button_follows_its_own_windows() {
        let hive = WindowButtonHit::Slot(3);
        // A hive's key reads as a slot of no windows.
        let hive_slot = |_| state(0, false);
        assert_eq!(
            refresh_of(FlyoutKind::Picker, hive, (None, true), hive_slot),
            Refresh::PickRows,
            "a hive's button holds no windows, so it never closes the pick"
        );
        assert_eq!(refresh_of(FlyoutKind::Picker, hive, (None, true), |_| None), Refresh::PickRows);
        assert_eq!(
            refresh_of(FlyoutKind::Picker, hive, (None, false), hive_slot),
            Refresh::Close,
            "an app's picker still closes with its last window"
        );
    }
}
