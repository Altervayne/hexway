//! Pinning a window button's app to the bar and unpinning it, from its menu.
//! The button stays where it is either way: a new pin takes the place in the
//! pin order that keeps the bar's order, and the bar's order keeps the
//! button's new key beside its old one. A pin made here is trusted as it is
//! made; one written by hand or imported asks on its first launch. A window
//! whose app is pinned, its button bound to the pin or not (a bar that shows
//! no pins), offers "Unpin from bar". What cannot be pinned says why, on the
//! menu's row and on the run chip, never silently.

// -- Crate Imports --
use super::AppState;
use crate::app::windows::app_lookup::same_pin_target;
use crate::app::windows::grouping::{ListSlot, order_after_edit, pin_insert_index};
use crate::app::windows::pin_target::{PinRefusal, PinTarget, pin_target_of};
use crate::config::{BarPart, PinStep, pin_from_menu, pinned_id, unpin_from_bar};
use crate::locale::TextKey;
use crate::platform::WindowHandle;
use crate::ui::copy::{
    PIN_ALREADY, PIN_NO_PROGRAM, PIN_TO_BAR, PIN_TO_DOCK, PIN_WITH_OPTIONS, Phrase, UNPIN_FROM_BAR,
    UNPIN_FROM_DOCK,
};

/// The words that pin and unpin an icon on a bar that is `part`: a dock's say
/// the dock.
fn pin_words(part: BarPart) -> (TextKey, TextKey) {
    match part {
        BarPart::Dock => (PIN_TO_DOCK, UNPIN_FROM_DOCK),
        BarPart::Whole | BarPart::TopBar => (PIN_TO_BAR, UNPIN_FROM_BAR),
    }
}

impl AppState {
    /// The pin and unpin words of the icons on `bar`.
    pub(super) fn pin_words_on(&self, bar: WindowHandle) -> (TextKey, TextKey) {
        let part = self.bars.iter().find(|instance| instance.handle == bar).map(|instance| instance.spec.part);
        pin_words(part.unwrap_or(BarPart::Whole))
    }

    /// What pinning the slot's app pins, or the words for why it cannot be.
    pub(super) fn slot_pin_target(&self, slot: &ListSlot) -> Result<PinTarget, TextKey> {
        let entry = slot
            .windows
            .first()
            .and_then(|bits| self.windows.model.entry(*bits))
            .ok_or(PIN_NO_PROGRAM)?;
        pin_target_of(entry, &self.windows.lookup).map_err(|refusal| match refusal {
            PinRefusal::NoProgram => PIN_NO_PROGRAM,
            PinRefusal::WithOptions => PIN_WITH_OPTIONS,
        })
    }

    /// The pin the slot's app has: the one its button is bound to, else the
    /// one of the target pinning it would pin.
    pub(super) fn slot_pin_id(&self, slot: &ListSlot) -> Option<String> {
        let store = self.settings.session.store();
        if let Some(pin) = slot.pin.and_then(|index| store.pins().get(index)) {
            return Some(pin.id.clone());
        }
        pinned_id(store, &self.slot_pin_target(slot).ok()?.target, &same_pin_target)
    }

    /// Pin the slot's app to the bar, where its button already is on `bar`.
    pub(super) fn pin_slot(&mut self, bar: WindowHandle, slot: &ListSlot) {
        let target = match self.slot_pin_target(slot) {
            Ok(target) => target,
            Err(line) => return self.say_pin_refused(slot, line),
        };
        let shown = self.shown_slots(bar);
        let at = pin_insert_index(&shown, slot.key).unwrap_or(usize::MAX);
        let held = self.held_ids();
        let planned = pin_from_menu(
            self.settings.session.store(),
            (&target.target, target.target_path.as_deref()),
            at,
            (&mut self.record_ids, &held),
            &same_pin_target,
        );
        // Pinned since the menu opened.
        let Some((_, steps)) = planned else {
            return self.say_pin_refused(slot, PIN_ALREADY);
        };
        for step in steps {
            match step {
                PinStep::Commit(operations) if !self.commit_bar_edit(self.pin_words_on(bar).0, &operations) => return,
                PinStep::Commit(_) => {}
                PinStep::Trust(entries) => self.trust_made_pin(entries),
            }
        }
        self.keep_slot_place(bar, slot, &shown);
    }

    /// Say on the run chip why the slot's app was not pinned.
    fn say_pin_refused(&mut self, slot: &ListSlot, line: TextKey) {
        let name = Phrase::verbatim(self.slot_app_name(slot));
        self.say_on_chip(name, Phrase::new(line));
    }

    /// Unpin the slot's app from the bar; its windows keep their button's
    /// place.
    pub(super) fn unpin_slot(&mut self, bar: WindowHandle, slot: &ListSlot) {
        let Some(id) = self.slot_pin_id(slot) else {
            return;
        };
        let shown = self.shown_slots(bar);
        let operations = unpin_from_bar(self.settings.session.store(), &id);
        self.commit_bar_edit(self.pin_words_on(bar).1, &operations);
        self.keep_slot_place(bar, slot, &shown);
    }

    /// The slots `bar` shows, in order.
    fn shown_slots(&self, bar: WindowHandle) -> Vec<ListSlot> {
        self.windows
            .slots_by_bar
            .iter()
            .find(|(handle, _)| *handle == bar)
            .map(|(_, slots)| slots.clone())
            .unwrap_or_default()
    }

    /// An edit may have given the button of `slot`'s windows a new key: `bar`
    /// keeps it where it was shown, among `shown`.
    fn keep_slot_place(&mut self, bar: WindowHandle, slot: &ListSlot, shown: &[ListSlot]) {
        let now = self.shown_slots(bar);
        let Some(order) = order_after_edit(self.dragged_order(bar), shown, slot, &now) else {
            return;
        };
        self.keep_order(bar, order);
        self.refresh_window_lists();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::pin_words;
    use crate::config::BarPart;
    use crate::locale::Catalog;

    #[test]
    fn an_icon_in_a_dock_is_pinned_to_the_dock_and_any_other_to_the_bar() {
        let english = Catalog::english();
        let said = |part| {
            let (pin, unpin) = pin_words(part);
            (english.text(pin), english.text(unpin))
        };
        assert_eq!(said(BarPart::Dock), ("Pin to dock", "Unpin from dock"));
        assert_eq!(said(BarPart::Whole), ("Pin to bar", "Unpin from bar"));
    }
}
