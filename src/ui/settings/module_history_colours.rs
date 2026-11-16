//! The Colours view's controls in the history window: Pick, the three
//! formats' rows (a click copies the colour shown in that format), Swap, and
//! the strip's copy format, which is the setting the colour history window
//! and Hexpick's settings page share, so a choice here is a change to
//! Hexpick's file and nothing of the window's own. A copy goes out as an act
//! of the application, which says "Copied" once the clipboard took it.

// -- Crate Imports --
use super::SettingsView;
use super::outcome::{ColourAction, SettingsAction, SettingsOutcome, StepRow};
use super::rows::RowId;
use super::target::Target;
use crate::ui::hexpick::{FORMATS, colour_in_format};
use crate::ui::module_history::{HistoryFilter, WindowTarget, format_at, format_key};
use crate::ui::HistoryAction;

impl SettingsView {
    /// Whether the window lists everything: the All filter and no search.
    pub fn modules_shows_all(&self) -> bool {
        self.modules.as_ref().is_some_and(|state| state.filter == HistoryFilter::All && state.search.is_empty())
    }

    /// Show `filter`, as an entry point asks: the search is emptied and an
    /// open sheet, menu or confirm closed, so the filter shows whole. A removal
    /// held for Undo is left alone. Whether anything changed.
    pub fn modules_show_filter(&mut self, filter: HistoryFilter) -> bool {
        let Some(state) = self.modules.as_mut() else {
            return false;
        };
        let mut changed = state.clear_search();
        changed |= state.cancel_confirm();
        changed |= state.close_menu();
        changed |= state.dismiss_sheet();
        let switched = state.select_filter(filter);
        if changed || switched {
            self.focus = Some(Target::ModulesHistory(WindowTarget::Rail));
            self.caret = None;
            self.caret_generation += 1;
            self.modules_flush_view_change();
        }
        changed || switched
    }

    /// What activating a control of the Colours view does, or `None` for one
    /// that is not its own.
    pub(super) fn modules_colour_activate(&mut self, target: WindowTarget) -> Option<SettingsOutcome> {
        match target {
            WindowTarget::ColourPick => Some(SettingsOutcome::action(SettingsAction::Colour(ColourAction::Pick))),
            WindowTarget::ColourFormat(index) => {
                let state = self.modules.as_ref()?;
                let (colour, format) = (state.shown_colour()?, format_at(index)?);
                let action = HistoryAction::CopyAs { key: format_key(index), text: colour_in_format(format, colour) };
                Some(SettingsOutcome::action(SettingsAction::ModulesHistory(action)))
            }
            WindowTarget::ColourSwap => Some(SettingsOutcome::redraw(self.modules.as_mut()?.swap_colours())),
            WindowTarget::FormatChoice(index) => {
                self.focus = Some(Target::ModulesHistory(WindowTarget::FormatSeg));
                Some(self.modules_choose_format(index))
            }
            WindowTarget::FormatSeg => {
                let shown = self.modules.as_ref()?.format();
                let chosen = FORMATS.iter().position(|(format, _)| *format == shown)?;
                Some(self.modules_choose_format((chosen + 1) % FORMATS.len()))
            }
            _ => None,
        }
    }

    /// Choose format `index` as the one colours are copied in: a change to
    /// Hexpick's copy format, none when it is the one chosen already.
    fn modules_choose_format(&mut self, index: usize) -> SettingsOutcome {
        match self.choice_change(RowId::CopyFormat, index) {
            Some((label, operation)) => SettingsOutcome::action(SettingsAction::ScreenTool { label, operation, coalesce: Some(StepRow(RowId::CopyFormat)) }),
            None => SettingsOutcome::redraw(true),
        }
    }

    /// The stops of Tab in the Colours view's column, after the list: Pick,
    /// the formats while a colour is shown, and Swap while one is set against.
    pub(super) fn modules_dock_stops(&self) -> Vec<WindowTarget> {
        let Some(state) = self.modules.as_ref().filter(|state| state.colours_view()) else {
            return Vec::new();
        };
        let mut stops = vec![WindowTarget::ColourPick];
        if state.shown_colour().is_some() {
            stops.extend((0..FORMATS.len()).map(WindowTarget::ColourFormat));
            stops.extend(state.against_key().map(|_| WindowTarget::ColourSwap));
        }
        stops
    }
}
