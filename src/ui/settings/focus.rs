//! Where Tab and Shift+Tab take the focus: every control that answers in the
//! order it is drawn (Back while it can go back, the search, the rail, the
//! header's parent page, the rows, the status line), a segmented choice and
//! the swatches once each (on what is chosen), the rail once (on the page
//! shown), scrolling a stop in the content into view. In the editor window
//! the step list is one stop, its rows walked with Up and Down, and the
//! first Tab with nothing focused lands on the name.

// -- Crate Imports --
use super::SettingsView;
use super::editor::EditorRow;
use super::outcome::SettingsOutcome;
use super::pages::Page;
use super::ring_page::{RingPart, in_sheet};
use super::rows::RowId;
use super::target::Target;
use crate::render::LogicalRect;

impl SettingsView {
    /// Tab: the next place the focus can rest, in the order things are drawn.
    pub(in crate::ui) fn move_focus(&mut self, forward: bool) -> SettingsOutcome {
        let applied = self.leave_field();
        let stops: Vec<Target> = self
            .hits
            .iter()
            .map(|(_, target)| *target)
            .filter(|target| self.is_focus_stop(*target))
            .collect();
        if stops.is_empty() {
            return applied.unwrap_or_else(SettingsOutcome::unchanged);
        }
        let current = self
            .focus
            .and_then(|focus| stops.iter().position(|stop| self.same_stop(*stop, focus)));
        let name = [Target::Field(RowId::Editor(EditorRow::Name)), Target::Field(RowId::HiveName)];
        let named = stops.iter().position(|stop| self.page == Page::Record && name.contains(stop));
        let next = match (current, forward) {
            (Some(index), true) => (index + 1) % stops.len(),
            (Some(index), false) => (index + stops.len() - 1) % stops.len(),
            (None, true) => named.unwrap_or(0),
            (None, false) => stops.len() - 1,
        };
        self.focus = Some(stops[next]);
        if let Some(bounds) = self
            .hits
            .iter()
            .find(|(_, target)| *target == stops[next])
            .map(|(bounds, _)| *bounds)
        {
            let viewport = self.regions().viewport;
            // Only a stop in the content scrolls it; the rail scrolls its own.
            self.rail_reveal = matches!(stops[next], Target::Nav(_));
            let outside = matches!(
                stops[next],
                Target::Back | Target::Search | Target::Nav(_) | Target::Crumb(_)
                    | Target::GuardKeep | Target::GuardRevert | Target::TrialKeep | Target::StatusAction
                    | Target::HeaderAction | Target::Done
            ) || in_sheet(stops[next]);
            if !outside {
                let content = bounds.top - viewport.top + self.scroll;
                self.scroll_into_view(LogicalRect {
                    top: content,
                    bottom: content + bounds.height(),
                    ..bounds
                });
            }
        }
        applied.unwrap_or_else(|| SettingsOutcome::redraw(true))
    }

    /// Whether the focus stops on `target`: a segmented choice once, on its
    /// chosen option; the rail once, on the page shown.
    fn is_focus_stop(&self, target: Target) -> bool {
        match target {
            Target::Nav(page) => page == self.page,
            Target::Back => self.can_go_back(),
            Target::Segment(row, index) => self.chosen(row).unwrap_or(0) == index,
            Target::MapScreen(index) => index == self.selected_screen(),
            Target::MapEdge(..) => false,
            Target::Swatch(index) => index == self.chosen_swatch(),
            Target::StepRow(index) => index == self.step_list_stop(),
            Target::Ring(RingPart::Sheet) => false,
            Target::Ring(part @ RingPart::Offer(_)) => self.ring_offer_stop() == Some(part),
            other => other.takes_focus(),
        }
    }

    /// The step row the step list's one stop rests on: the one focused, else
    /// the open step's, else the first.
    fn step_list_stop(&self) -> usize {
        match self.focus {
            Some(Target::StepRow(index)) => index,
            _ => self.model.editor.expanded_step().map_or(0, |(index, _)| index),
        }
    }

    fn same_stop(&self, stop: Target, focus: Target) -> bool {
        match (stop, focus) {
            (Target::Nav(_), Target::Nav(_)) => true,
            (Target::Segment(row, _), Target::Segment(focused, _)) => row == focused,
            (Target::Swatch(_), Target::Swatch(_)) => true,
            (Target::MapScreen(_), Target::MapScreen(_)) => true,
            (Target::StepRow(_), Target::StepRow(_)) => true,
            (Target::Ring(RingPart::Offer(_)), Target::Ring(RingPart::Offer(_))) => true,
            _ => stop == focus,
        }
    }
}
