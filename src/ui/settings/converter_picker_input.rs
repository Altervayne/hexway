//! The converter window's unit picker under the keyboard and the pointer. A
//! unit button opens the sheet on Enter, Space or a click; while it is open
//! Up and Down move its highlight, Enter takes the unit, letters and Backspace
//! write the jump chip, Esc closes it, and a press anywhere off the sheet
//! closes it too. The unit chosen is shown at once and the focus rests on the
//! button the sheet opened from.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::converter_mode::ConverterAction;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::target::Target;
use crate::ui::converter::{ConverterTarget, Side, Travel};
use crate::ui::start::converter_core::UnitRef;
use crate::ui::start::{StartKey, StartModifiers};

/// What typing in the jump asks: a draw, and the application's clock to
/// clear the letters when their time is up.
fn typed(changed: bool) -> SettingsOutcome {
    match changed {
        true => SettingsOutcome::action(SettingsAction::Converter(ConverterAction::JumpTyped)),
        false => SettingsOutcome::unchanged(),
    }
}

impl SettingsView {
    /// Open `side`'s picker, or close it when it is open for `side`; the
    /// button has the focus either way.
    pub(super) fn converter_toggle_picker(&mut self, side: Side) -> SettingsOutcome {
        let Some(state) = self.converter.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        state.toggle_picker(side);
        self.focus = Some(Target::Converter(ConverterTarget::Unit(side)));
        SettingsOutcome::redraw(true)
    }

    /// Take `unit` in the open picker, closing it.
    pub(super) fn converter_pick(&mut self, unit: UnitRef) -> SettingsOutcome {
        let catalog = self.catalog;
        let Some(state) = self.converter.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let Some(side) = state.picker_side() else {
            return SettingsOutcome::unchanged();
        };
        state.pick_in_picker(Some(unit), catalog);
        self.focus = Some(Target::Converter(ConverterTarget::Unit(side)));
        SettingsOutcome::redraw(true)
    }

    /// Close the open picker, the focus back on its button. `None` when no
    /// picker is open.
    pub(super) fn converter_close_picker(&mut self) -> Option<SettingsOutcome> {
        let state = self.converter.as_mut()?;
        let side = state.picker_side()?;
        state.close_picker();
        self.focus = Some(Target::Converter(ConverterTarget::Unit(side)));
        Some(SettingsOutcome::redraw(true))
    }

    /// A key with the picker open: the outcome when the picker takes it,
    /// `None` when it is not open or the key is a window command (Tab, or a
    /// key with Control).
    pub(super) fn converter_picker_key(&mut self, key: StartKey, modifiers: StartModifiers, repeat: bool, now: Instant) -> Option<SettingsOutcome> {
        self.converter.as_ref()?.picker_side()?;
        // Control's keys and Tab are the window's; Shift or Alt with any other
        // key is the sheet's to swallow, so it never steps a unit under it.
        if modifiers.control || key == StartKey::Tab {
            return None;
        }
        if modifiers != StartModifiers::default() {
            return Some(SettingsOutcome::unchanged());
        }
        let catalog = self.catalog;
        let travel = match key {
            StartKey::Home => Some(Travel::First),
            StartKey::End => Some(Travel::Last),
            StartKey::PageUp => Some(Travel::Page(-1)),
            StartKey::PageDown => Some(Travel::Page(1)),
            _ => None,
        };
        if let Some(travel) = travel {
            return Some(SettingsOutcome::redraw(self.converter.as_mut()?.travel_picker(travel)));
        }
        match key {
            StartKey::Escape => self.converter_close_picker(),
            StartKey::Up | StartKey::Down => {
                let step = if key == StartKey::Down { 1 } else { -1 };
                let moved = self.converter.as_mut()?.step_picker(step);
                Some(SettingsOutcome::redraw(moved))
            }
            StartKey::Enter if repeat => Some(SettingsOutcome::unchanged()),
            StartKey::Enter => {
                self.converter.as_mut()?.pick_in_picker(None, catalog);
                Some(SettingsOutcome::redraw(true))
            }
            StartKey::Backspace => Some(typed(self.converter.as_mut()?.erase_in_picker(now, catalog))),
            _ => Some(SettingsOutcome::unchanged()),
        }
    }

    /// A typed letter with the picker open writes the jump chip and sends the
    /// highlight along. `None` when no picker is open.
    pub(super) fn converter_picker_character(&mut self, character: char, now: Instant) -> Option<SettingsOutcome> {
        let catalog = self.catalog;
        let state = self.converter.as_mut()?;
        state.picker_side()?;
        Some(typed(state.type_in_picker(character, now, catalog)))
    }

    /// The jump letters' clock at `now`: `None` when there are none, else
    /// whether they still show; letters whose time is up are let go.
    pub fn converter_jump_clock(&mut self, now: Instant) -> Option<bool> {
        self.converter.as_mut()?.settle_jump(now)
    }
}
