//! The converter window's rail under the keyboard and the pointer: the
//! search box taking text, its arrows and Enter, Up and Down and Home and End
//! in the rail, Ctrl+Up and Down from anywhere, a click on a row, a hit or the
//! clear button, and the wheel over the list.

// Submodules.
mod thumb;

// -- Crate Imports --
use super::SettingsView;
use super::outcome::SettingsOutcome;
use super::target::Target;
use crate::ui::controls::TextEdit;
use crate::ui::converter::{ConverterTarget, ScrollList, rail_column};

impl SettingsView {
    /// Edit the search box's text with `apply`; the page follows what it finds.
    pub(super) fn converter_search_edit(&mut self, apply: impl FnOnce(&mut TextEdit) -> bool) -> SettingsOutcome {
        let catalog = self.catalog;
        let changed = self.converter.as_mut().is_some_and(|state| state.edit_search(catalog, apply));
        if changed {
            self.caret_generation += 1;
        }
        SettingsOutcome::redraw(changed)
    }

    /// Enter in the search box: take the highlighted hit, end the search and
    /// go to From with its text selected. Nothing while there is no text.
    pub(super) fn converter_commit_search(&mut self) -> SettingsOutcome {
        let catalog = self.catalog;
        let Some(state) = self.converter.as_mut().filter(|state| state.rail.search.is_active()) else {
            return SettingsOutcome::unchanged();
        };
        state.commit_search(catalog);
        let stop = state.entry_stop();
        self.converter_take_focus(stop)
    }

    /// Esc: empty the search when it holds text, `None` when it holds none.
    pub(super) fn converter_clear_search(&mut self) -> Option<SettingsOutcome> {
        let state = self.converter.as_mut()?;
        if !state.clear_search() {
            return None;
        }
        self.caret_generation += 1;
        Some(SettingsOutcome::redraw(true))
    }

    /// Up or Down in the search box: the highlight moves while there are
    /// hits to move over, and Down leaves an empty box for the rail.
    pub(super) fn converter_search_arrow(&mut self, step: isize) -> SettingsOutcome {
        let catalog = self.catalog;
        let Some(state) = self.converter.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        match (state.rail.search.is_active(), step > 0) {
            (true, _) => SettingsOutcome::redraw(state.step_hit(step, catalog)),
            (false, true) => self.converter_take_focus(ConverterTarget::Rail),
            (false, false) => SettingsOutcome::unchanged(),
        }
    }

    /// Ctrl+Up and Down, and the rail's Up and Down: `step` kinds along the
    /// rail.
    pub(super) fn converter_step_category(&mut self, step: isize) -> SettingsOutcome {
        let catalog = self.catalog;
        let changed = self.converter.as_mut().is_some_and(|state| state.step_category(step, catalog));
        self.converter_settle_focus();
        SettingsOutcome::redraw(changed)
    }

    /// Home and End in the rail: its first kind, or its last.
    pub(super) fn converter_end_category(&mut self, last: bool) -> SettingsOutcome {
        let catalog = self.catalog;
        let changed = self.converter.as_mut().is_some_and(|state| state.go_to_end_category(last, catalog));
        self.converter_settle_focus();
        SettingsOutcome::redraw(changed)
    }

    /// A click on a row of the rail, a hit of the search or its clear button.
    pub(super) fn converter_rail_activate(&mut self, target: ConverterTarget) -> SettingsOutcome {
        let catalog = self.catalog;
        let Some(state) = self.converter.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        match target {
            ConverterTarget::Category(category) => {
                state.select_category(category, catalog);
                self.converter_take_focus(ConverterTarget::Rail)
            }
            ConverterTarget::Hit(at) => {
                state.commit_hit(at, catalog);
                let stop = state.entry_stop();
                self.converter_take_focus(stop)
            }
            ConverterTarget::SearchClear => {
                state.clear_search();
                self.converter_take_focus(ConverterTarget::Search)
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// After a press: the focus rests on a stop of the Tab order, never on a
    /// row or a hit, so what is typed next still lands in the box or rail.
    pub(super) fn converter_settle_press_focus(&mut self) {
        // A press off the sheet and its unit buttons closes the picker; one on
        // the sheet leaves the focus on the button it opened from.
        let on_sheet = matches!(
            self.pressed,
            Some(Target::Converter(
                ConverterTarget::Picker(_)
                    | ConverterTarget::PickerSheet
                    | ConverterTarget::Unit(_)
                    | ConverterTarget::Thumb(ScrollList::Picker)
                    | ConverterTarget::Track(ScrollList::Picker)
            ))
        );
        let side = self.converter.as_mut().and_then(|state| {
            let side = state.picker_side();
            if !on_sheet {
                state.close_picker();
            }
            side
        });
        match (self.focus, side) {
            (Some(Target::Converter(ConverterTarget::Picker(_) | ConverterTarget::PickerSheet)), Some(side)) => {
                self.focus = Some(Target::Converter(ConverterTarget::Unit(side)));
            }
            (Some(Target::Converter(ConverterTarget::Category(_) | ConverterTarget::Tool(_))), _) => {
                self.focus = Some(Target::Converter(ConverterTarget::Rail));
            }
            (Some(Target::Converter(ConverterTarget::RowCopy(at))), _) => self.focus = Some(Target::Converter(ConverterTarget::Row(at))),
            (Some(Target::Converter(ConverterTarget::Hit(_) | ConverterTarget::SearchClear)), _) => {
                self.focus = Some(Target::Converter(ConverterTarget::Search));
            }
            _ => {}
        }
    }

    /// The wheel by `notches`, up when positive: it scrolls the picker's list
    /// while one is open, else the rail's list while the pointer is over the
    /// column, and nothing else of the window.
    pub(super) fn converter_wheel(&mut self, notches: f32) -> SettingsOutcome {
        let open = self.converter.as_ref().is_some_and(|state| state.picker.is_some());
        let over = self.pointer_at.is_some_and(|at| rail_column(self.size).contains(at));
        let moved = self.converter.as_mut().is_some_and(|state| {
            let moved = match open {
                true => state.scroll_picker(-notches),
                false => over && state.rail.scroll_by(-notches),
            };
            state.hover_stale |= moved;
            moved
        });
        SettingsOutcome::redraw(moved)
    }
}
