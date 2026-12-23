//! The keys of Hexway's own windows' buttons and what a click on one does:
//! each window has a key of its own, apart from every app's; a press reads
//! whether its window is in front, and the click that follows minimizes it
//! when it was, brings it forward otherwise, and does nothing as the second
//! click of a double-click. The buttons come first on a bar. Each Hexsnap
//! editor's key carries its serial, so every open editor has its own.

// -- Crate Imports --
use super::settings_window::Pane;
use crate::app::windows::clicks::{
    ButtonState, ClickAct, ClickButton, ClickInput, PressActive, decide_click,
};
use crate::ui::WindowSlot;

/// The settings window's button and the editor window's, apart from every
/// app's.
pub(super) const SETTINGS_SLOT_KEY: u64 = 0x4845_5857_4159_5345;
pub(super) const RECORD_SLOT_KEY: u64 = 0x4845_5857_4159_4544;
pub(super) const HISTORY_SLOT_KEY: u64 = 0x4845_5857_4159_4849;
pub(super) const CONVERTER_SLOT_KEY: u64 = 0x4845_5857_4159_434F;
pub(super) const MODULES_SLOT_KEY: u64 = 0x4845_5857_4159_4D48;

/// The button key of `pane`'s window.
pub(super) fn pane_slot_key(pane: Pane) -> u64 {
    match pane {
        Pane::Settings => SETTINGS_SLOT_KEY,
        Pane::Record => RECORD_SLOT_KEY,
        Pane::ColourHistory => HISTORY_SLOT_KEY,
        Pane::Converter => CONVERTER_SLOT_KEY,
        Pane::ModulesHistory => MODULES_SLOT_KEY,
    }
}

/// The Hexsnap editors' buttons: this high half, then the editor's serial.
const SNAP_EDITOR_SLOT_KEYS: u64 = 0x4845_5853_0000_0000;

/// One of Hexway's own windows, as its button names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OwnWindow {
    Pane(Pane),
    /// A Hexsnap editor, by its serial.
    SnapEditor(u32),
}

/// The button key of the Hexsnap editor with `serial`.
pub(super) fn snap_editor_slot_key(serial: u32) -> u64 {
    SNAP_EDITOR_SLOT_KEYS | u64::from(serial)
}

/// The settings window whose button has `key`, when it is one.
pub(super) fn own_pane(key: u64) -> Option<Pane> {
    Pane::ALL.into_iter().find(|pane| pane_slot_key(*pane) == key)
}

/// The window whose button has `key`, when it is one of Hexway's own.
pub(super) fn own_window(key: u64) -> Option<OwnWindow> {
    let editor = (key & 0xFFFF_FFFF_0000_0000 == SNAP_EDITOR_SLOT_KEYS).then_some(OwnWindow::SnapEditor(key as u32));
    own_pane(key).map(OwnWindow::Pane).or(editor)
}

/// What a press on an own window's button with `key` sees: the window in
/// front or not.
pub(super) fn own_press(key: u64, in_front: bool) -> PressActive {
    let window = in_front.then_some(key as isize);
    PressActive::sample(false, window, window)
}

/// What a plain click on an own window's button with `key` does, from what
/// its press saw and whether a click on it just acted.
pub(super) fn own_click(key: u64, press: PressActive, just_acted: bool) -> ClickAct {
    let windows = [key as isize];
    let button = ButtonState {
        windows: &windows,
        just_launched: false,
        just_activated: just_acted,
        picker_open: false,
    };
    let input = ClickInput {
        button: ClickButton::Primary,
        control: false,
        shift: false,
    };
    decide_click(button, press, input).act
}

/// A bar's buttons with Hexway's own windows' first: the overflow takes
/// buttons from the end, so the way back to them stays on the bar.
pub(super) fn own_first(
    own: impl Iterator<Item = WindowSlot>,
    others: impl Iterator<Item = WindowSlot>,
) -> Vec<WindowSlot> {
    own.chain(others).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        CONVERTER_SLOT_KEY, HISTORY_SLOT_KEY, MODULES_SLOT_KEY, OwnWindow, RECORD_SLOT_KEY, SETTINGS_SLOT_KEY, own_click,
        own_first, own_pane, own_press, own_window, pane_slot_key, snap_editor_slot_key,
    };
    use crate::app::state::settings_window::Pane;
    use crate::app::windows::clicks::ClickAct;
    use crate::ui::WindowSlot;

    fn slot(key: u64) -> WindowSlot {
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
            own: own_window(key).is_some(),
            own_logo: None,
            face: None,
            badge: Default::default(),
        }
    }

    #[test]
    fn the_own_buttons_come_first_so_the_overflow_never_takes_them() {
        let others = (1..=20).map(slot);
        let own = [slot(SETTINGS_SLOT_KEY), slot(RECORD_SLOT_KEY)];
        let listed = own_first(own.into_iter(), others);
        assert_eq!((listed[0].key, listed[1].key), (SETTINGS_SLOT_KEY, RECORD_SLOT_KEY));
        assert_eq!(listed.len(), 22);
        let without = own_first(std::iter::empty(), (1..=3).map(slot));
        assert_eq!(
            without.iter().map(|slot| slot.key).collect::<Vec<_>>(),
            [1, 2, 3]
        );
    }

    #[test]
    fn each_own_button_minimizes_its_window_in_front_brings_it_forward_behind_and_ignores_a_second_click() {
        for key in [SETTINGS_SLOT_KEY, RECORD_SLOT_KEY, HISTORY_SLOT_KEY, CONVERTER_SLOT_KEY, MODULES_SLOT_KEY] {
            let window = key as isize;
            assert_eq!(own_click(key, own_press(key, true), false), ClickAct::Minimize(window));
            assert_eq!(own_click(key, own_press(key, false), false), ClickAct::Activate(window));
            assert_eq!(own_click(key, own_press(key, false), true), ClickAct::Nothing);
            assert_eq!(own_click(key, own_press(key, true), true), ClickAct::Nothing);
        }
        assert_eq!(own_pane(RECORD_SLOT_KEY), Some(Pane::Record));
        assert_eq!(own_pane(HISTORY_SLOT_KEY), Some(Pane::ColourHistory));
        assert_eq!(own_pane(CONVERTER_SLOT_KEY), Some(Pane::Converter));
        assert_eq!(own_pane(MODULES_SLOT_KEY), Some(Pane::ModulesHistory));
        assert_eq!(own_pane(7), None);
    }

    #[test]
    fn every_pane_has_its_own_key_and_the_key_leads_back_to_it() {
        for pane in Pane::ALL {
            assert_eq!(own_pane(pane_slot_key(pane)), Some(pane));
            assert_eq!(own_window(pane_slot_key(pane)), Some(OwnWindow::Pane(pane)));
        }
    }

    #[test]
    fn each_hexsnap_editor_has_a_button_of_its_own_that_acts_as_an_own_window_s() {
        for serial in [0, 1, 7, u32::MAX] {
            let key = snap_editor_slot_key(serial);
            assert_eq!(own_window(key), Some(OwnWindow::SnapEditor(serial)), "{serial}");
            assert_eq!(own_pane(key), None, "no settings window's");
            assert!(Pane::ALL.into_iter().all(|pane| pane_slot_key(pane) != key));
            let window = key as isize;
            assert_eq!(own_click(key, own_press(key, true), false), ClickAct::Minimize(window));
            assert_eq!(own_click(key, own_press(key, false), false), ClickAct::Activate(window));
            assert_eq!(own_click(key, own_press(key, false), true), ClickAct::Nothing);
        }
        assert_ne!(snap_editor_slot_key(1), snap_editor_slot_key(2));
        assert_eq!(own_window(7), None, "an app's button");
        let listed = own_first([slot(snap_editor_slot_key(3))].into_iter(), (1..=20).map(slot));
        assert_eq!(listed[0].key, snap_editor_slot_key(3), "first on the bar, past the overflow's reach");
    }
}
