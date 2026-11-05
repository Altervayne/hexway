//! What the unit picker does to the window: opening on a side's unit and
//! closing, the highlight stepped or sent by typed letters, a unit taken, the
//! wheel. A unit taken is shown at once and closes the sheet; the number in
//! the field typed in carries over, as when the unit is stepped.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::model::Side;
use super::picker::{Picker, Travel};
use super::picker_jump::find;
use super::window::ConverterState;
use crate::locale::Catalog;
use crate::ui::start::converter_core::UnitRef;

impl ConverterState {
    /// The side whose picker is open, if one is.
    pub(in crate::ui) fn picker_side(&self) -> Option<Side> {
        self.picker.as_ref().map(Picker::side)
    }

    /// Open `side`'s picker, or close it when it is open for `side` already.
    pub(in crate::ui) fn toggle_picker(&mut self, side: Side) {
        self.picker = match self.picker_side() == Some(side) {
            true => None,
            false => Some(Picker::open(side, self.model.category(), self.model.unit(side))),
        };
    }

    /// Close the picker. Reports whether one was open.
    pub(in crate::ui) fn close_picker(&mut self) -> bool {
        self.picker.take().is_some()
    }

    /// Move the highlight `step` units, round the ends. Reports whether it
    /// moved.
    pub(in crate::ui) fn step_picker(&mut self, step: isize) -> bool {
        self.picker.as_mut().is_some_and(|picker| picker.step(step))
    }

    /// Add a typed letter to the jump and send the highlight to the unit it
    /// leads to. Reports whether anything changed; a control character, or a
    /// space before any letter, is no letter.
    pub(in crate::ui) fn type_in_picker(&mut self, character: char, now: Instant, catalog: &Catalog) -> bool {
        let Some(picker) = self.picker.as_mut() else {
            return false;
        };
        if character.is_control() || (character == ' ' && picker.jump.is_empty()) {
            return false;
        }
        picker.jump.push(character, now);
        follow_jump(picker, now, catalog);
        true
    }

    /// Take the last letter off the jump. Reports whether there was one.
    pub(in crate::ui) fn erase_in_picker(&mut self, now: Instant, catalog: &Catalog) -> bool {
        let Some(picker) = self.picker.as_mut() else {
            return false;
        };
        let had = picker.jump.pop(now);
        follow_jump(picker, now, catalog);
        had
    }

    /// Show `chosen`, else the highlighted unit, in the side the picker is
    /// open for, and close it. Reports whether anything changed.
    pub(in crate::ui) fn pick_in_picker(&mut self, chosen: Option<UnitRef>, catalog: &Catalog) -> bool {
        let Some(picker) = self.picker.take() else {
            return false;
        };
        let Some(unit) = chosen.or_else(|| picker.highlighted()) else {
            return true;
        };
        self.model.pick_unit(picker.side(), unit, catalog);
        true
    }

    /// Scroll the picker by `notches` wheel notches, down when positive.
    /// Reports whether the list moved.
    pub(in crate::ui) fn scroll_picker(&mut self, notches: f32) -> bool {
        self.picker.as_mut().is_some_and(|picker| picker.scroll_by(notches))
    }

    /// Let go of jump letters whose time is up at `now`: `None` when there
    /// were none, else whether they still show.
    pub(in crate::ui) fn settle_jump(&mut self, now: Instant) -> Option<bool> {
        self.picker.as_mut()?.jump.settle(now)
    }

    /// The letters the jump chip shows at `now`.
    pub(in crate::ui) fn jump_text(&self, now: Instant) -> Option<&str> {
        self.picker.as_ref()?.jump.text(now)
    }

    /// Keep what a frame settled of the picker's list: where it is scrolled
    /// to and how far it goes.
    pub(in crate::ui) fn settle_picker(&mut self, (scroll, limit, room): (f32, f32, f32)) {
        if let Some(picker) = self.picker.as_mut() {
            picker.settle(scroll, limit, room);
        }
    }

    /// Send the highlight to the first or last unit, or a page along,
    /// stopping at the ends. Reports whether it moved.
    pub(in crate::ui) fn travel_picker(&mut self, motion: Travel) -> bool {
        self.picker.as_mut().is_some_and(|picker| picker.travel(motion))
    }
}

/// Send the highlight to the unit the letters typed lead to, if any.
fn follow_jump(picker: &mut Picker, now: Instant, catalog: &Catalog) {
    let target = picker.jump.text(now).and_then(|typed| find(typed, &picker.units(), catalog));
    if let Some(unit) = target {
        picker.highlight_unit(unit);
    }
}
