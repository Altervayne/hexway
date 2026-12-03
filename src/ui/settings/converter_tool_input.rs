//! The converter window's Tools pages and density field under the keyboard
//! and the pointer: the rows' text edited like any field, Tab's stops for
//! the page showing, a row's code copied by Enter or its button, a row of
//! the rail chosen.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::converter_input::Typed;
use super::converter_mode::ConverterAction;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::target::Target;
use crate::locale::Catalog;
use crate::ui::controls::TextEdit;
use crate::ui::converter::{ConverterState, ConverterTarget, Side, Tool};

/// The focus stops of the unit page in Tab order, Copy last, with the density
/// field before it while a pixel is a unit.
const UNIT_STOPS: [ConverterTarget; 8] = [
    ConverterTarget::Search,
    ConverterTarget::Rail,
    ConverterTarget::Field(Side::From),
    ConverterTarget::Unit(Side::From),
    ConverterTarget::Swap,
    ConverterTarget::Field(Side::To),
    ConverterTarget::Unit(Side::To),
    ConverterTarget::Copy,
];

/// Edit the text field `typed` of `state` with `apply`. Reports whether
/// anything the field draws changed.
pub(super) fn edit_in(state: &mut ConverterState, typed: Typed, catalog: &Catalog, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
    match typed {
        Typed::Number(side) => state.model.edit(side, catalog, apply),
        Typed::Search => state.edit_search(catalog, apply),
        Typed::Row(at) => state.edit_row(at, apply),
        Typed::Dpi => state.model.edit_dpi(catalog, apply),
    }
}

impl SettingsView {
    /// Whether a Tools page shows in place of the unit page.
    pub(super) fn converter_on_tool(&self) -> bool {
        self.converter.as_ref().is_some_and(|state| state.tools.shown().is_some())
    }

    /// The stops of Tab for the page showing: Copy only while it has a
    /// result, the density field only while a pixel is a unit, and on a Tools
    /// page the rows of its card.
    pub(super) fn converter_stops(&self) -> Vec<ConverterTarget> {
        let Some(state) = self.converter.as_ref() else {
            return Vec::new();
        };
        if state.tools.shown().is_some() {
            let rows = (0..state.tools.row_count()).map(ConverterTarget::Row);
            let mut stops: Vec<ConverterTarget> = [ConverterTarget::Search, ConverterTarget::Rail].into_iter().chain(rows).collect();
            if state.tools.shown() == Some(Tool::Bases) {
                stops.push(ConverterTarget::ModeChoice);
                if state.tools.bases().format().has_width() {
                    stops.push(ConverterTarget::WidthChoice);
                }
            }
            return stops;
        }
        let copies = state.model.copy_text(self.catalog).is_some();
        let mut stops = Vec::new();
        for stop in UNIT_STOPS {
            if stop == ConverterTarget::Copy && state.model.shows_dpi() {
                stops.push(ConverterTarget::Dpi);
            }
            if copies || stop != ConverterTarget::Copy {
                stops.push(stop);
            }
        }
        stops
    }

    /// After the page changed: a focus on a control the new page lacks (a
    /// field, a unit button, Swap, Copy, the density field or a row that is
    /// not there) moves to the page's first stop.
    pub(super) fn converter_settle_focus(&mut self) -> SettingsOutcome {
        let Some(Target::Converter(
            lost @ (ConverterTarget::Field(_)
            | ConverterTarget::Unit(_)
            | ConverterTarget::Swap
            | ConverterTarget::Copy
            | ConverterTarget::Dpi
            | ConverterTarget::Row(_)
            | ConverterTarget::ModeChoice
            | ConverterTarget::WidthChoice),
        )) = self.focus
        else {
            return SettingsOutcome::unchanged();
        };
        let Some(entry) = self.converter.as_ref().map(ConverterState::entry_stop) else {
            return SettingsOutcome::unchanged();
        };
        if self.converter_stops().contains(&lost) {
            return SettingsOutcome::unchanged();
        }
        self.converter_take_focus(entry)
    }

    /// Edit row `at` of the page showing with `apply`.
    pub(super) fn converter_row_edit(&mut self, at: usize, apply: impl FnOnce(&mut TextEdit) -> bool) -> SettingsOutcome {
        let changed = self.converter.as_mut().is_some_and(|state| state.edit_row(at, apply));
        if changed {
            self.caret_generation += 1;
        }
        SettingsOutcome::redraw(changed)
    }

    /// Edit the density field with `apply`.
    pub(super) fn converter_dpi_edit(&mut self, apply: impl FnOnce(&mut TextEdit) -> bool) -> SettingsOutcome {
        let catalog = self.catalog;
        let changed = self.converter.as_mut().is_some_and(|state| state.model.edit_dpi(catalog, apply));
        if changed {
            self.caret_generation += 1;
        }
        SettingsOutcome::redraw(changed)
    }

    /// Enter on a row of a Tools page: copy its code.
    pub(super) fn converter_copy_row(&mut self, at: usize, began: Instant) -> SettingsOutcome {
        let Some(state) = self.converter.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        match state.row_code(at) {
            Some(code) => {
                state.copied_at = Some(began);
                state.copied_row = Some(at);
                SettingsOutcome::action(SettingsAction::Converter(ConverterAction::Copy(code)))
            }
            None => SettingsOutcome::unchanged(),
        }
    }

    /// Choose on the Number bases page: an option pressed, or the choice with
    /// the focus moved on to the next (`forward`) or the previous option.
    /// Choosing minus sign takes the width away, and a focus on it with it.
    pub(super) fn converter_choose(&mut self, target: ConverterTarget, forward: bool) -> SettingsOutcome {
        let Some(state) = self.converter.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let changed = match target {
            ConverterTarget::Mode(at) => state.choose_mode(at),
            ConverterTarget::Width(at) => state.choose_width(at),
            ConverterTarget::ModeChoice | ConverterTarget::WidthChoice => state.step_choice(target, forward),
            _ => false,
        };
        if changed && !state.tools.bases().format().has_width() && self.focus == Some(Target::Converter(ConverterTarget::WidthChoice)) {
            self.focus = Some(Target::Converter(ConverterTarget::ModeChoice));
        }
        SettingsOutcome::redraw(changed)
    }

    /// Whether the focus is on the mode or the width choice.
    pub(super) fn converter_on_choice(&self) -> bool {
        matches!(self.focus, Some(Target::Converter(ConverterTarget::ModeChoice | ConverterTarget::WidthChoice)))
    }

    /// Move the choice with the focus on, to the next option when `forward`.
    pub(super) fn converter_step_choice(&mut self, forward: bool) -> SettingsOutcome {
        match self.focus {
            Some(Target::Converter(choice)) if self.converter_on_choice() => self.converter_choose(choice, forward),
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// A press on a row of the rail's Tools group: show its page.
    pub(super) fn converter_tool_activate(&mut self, target: ConverterTarget) -> SettingsOutcome {
        let ConverterTarget::Tool(tool) = target else {
            return SettingsOutcome::unchanged();
        };
        if let Some(state) = self.converter.as_mut() {
            state.select_tool(tool);
        }
        self.converter_take_focus(ConverterTarget::Rail)
    }
}
