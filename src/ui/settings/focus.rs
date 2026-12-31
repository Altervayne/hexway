//! Where Tab and Shift+Tab take the focus: every control that answers in the
//! order it is drawn (Back while it can go back, the search, the rail, the
//! header's parent page, the rows, the status line), a segmented choice and the
//! swatches once each (on what is chosen), the rail once (on the page shown)
//! and its chevron, scrolling a stop in the content into view, one past the
//! viewport's edge too, and waiting for a frame where what follows is not known
//! yet. Coming to the content from elsewhere, Tab takes what is in view, else
//! the stop nearest to it. In the editor window the step list is one stop, its
//! rows walked with Up and Down, and the first Tab with nothing focused lands
//! on the name.

// -- Crate Imports --
use super::SettingsView;
use super::content_draw::shifted;
use super::editor::EditorRow;
use super::outcome::SettingsOutcome;
use super::pages::Page;
use super::pictures::preset_stop;
use super::ring_page::{RingPart, in_sheet};
use super::rows::RowId;
use super::target::Target;
use crate::render::LogicalRect;

impl SettingsView {
    /// Tab: the next place the focus can rest, in the order things are drawn.
    pub(in crate::ui) fn move_focus(&mut self, forward: bool) -> SettingsOutcome {
        let applied = self.leave_field();
        let kept = |target: Target| target == Target::Unseen || self.is_focus_stop(target);
        let (places, stops): (Vec<LogicalRect>, Vec<Target>) = self.hits.iter().filter(|(_, target)| kept(*target)).copied().unzip();
        if stops.iter().all(|stop| *stop == Target::Unseen) {
            return applied.unwrap_or_else(SettingsOutcome::unchanged);
        }
        let current = self
            .focus
            .and_then(|focus| stops.iter().position(|stop| self.same_stop(*stop, focus)));
        let name = [Target::Field(RowId::Editor(EditorRow::Name)), Target::Field(RowId::HiveName)];
        let named = stops.iter().position(|stop| self.page == Page::Record && name.contains(stop));
        let step = |from: usize| (from + if forward { 1 } else { stops.len() - 1 }) % stops.len();
        let mut next = match (current, forward) {
            (Some(index), _) => step(index),
            (None, true) => named.unwrap_or(0),
            (None, false) => stops.len() - 1,
        };
        if current.is_some_and(|index| in_content(stops[index])) {
            if stops[next] == Target::Unseen {
                return applied.unwrap_or_else(|| SettingsOutcome::redraw(true));
            }
        } else {
            let mut nearest: Option<(f32, usize)> = None;
            for _ in 0..stops.len() {
                let away = self.distance_from_view(places[next]);
                if stops[next] != Target::Unseen && !(in_content(stops[next]) && away > 0.0) {
                    break;
                }
                if stops[next] != Target::Unseen && nearest.is_none_or(|(least, _)| away < least) {
                    nearest = Some((away, next));
                }
                next = step(next);
            }
            if let Some((_, index)) = nearest.filter(|_| !in_content(stops[next]) || stops[next] == Target::Unseen) {
                next = index;
            }
        }
        self.focus = Some(stops[next]);
        self.beyond.focus_block = None;
        // Only a stop in the content scrolls it; the rail scrolls its own.
        self.rail_reveal = matches!(stops[next], Target::Nav(_) | Target::Fold(_));
        if in_content(stops[next]) {
            // As the last frame drew it, which a second Tab may outrun.
            let content = shifted(places[next], self.beyond.drawn_scroll - self.regions().viewport.top);
            self.scroll_into_view(content);
        }
        applied.unwrap_or_else(|| SettingsOutcome::redraw(true))
    }

    /// How far a stop of the content, drawn at `bounds`, is out of view; zero
    /// while some of it shows.
    pub(super) fn distance_from_view(&self, bounds: LogicalRect) -> f32 {
        let viewport = self.regions().viewport;
        let bounds = shifted(bounds, self.beyond.drawn_scroll - self.scroll);
        (viewport.top - bounds.bottom + 1.0).max(bounds.top - viewport.bottom + 1.0).max(0.0)
    }

    /// Whether the focus stops on `target`: a segmented choice once, on its
    /// chosen option; the rail once, on the page shown.
    pub(super) fn is_focus_stop(&self, target: Target) -> bool {
        match target {
            Target::Nav(page) => page == self.rail_place(&self.listed_pages()),
            Target::Back => self.can_go_back(),
            Target::Segment(RowId::Preset, index) => preset_stop(&self.model) == index,
            Target::Segment(row, index) => self.chosen(row).unwrap_or(0) == index,
            Target::MapScreen(index) => index == self.selected_screen(),
            Target::MapEdge(..) => false,
            Target::Swatch(index) => index == self.chosen_swatch(),
            Target::StepRow(index) => index == self.step_list_stop(),
            Target::Ring(RingPart::Sheet) => false,
            Target::Ring(part @ RingPart::Offer(_)) => self.ring_offer_stop() == Some(part),
            // The ring, or the list, is one stop; what it holds besides is
            // reached from there by key, or by the strip.
            Target::Ring(RingPart::Slot(at)) => at == self.ring_stop(),
            Target::Ring(RingPart::Shut(_) | RingPart::Gap(_) | RingPart::Edit(_) | RingPart::Remove(_) | RingPart::BackCell) => {
                false
            }
            Target::Ring(RingPart::View(index)) => index == self.ring_view_index(),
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

    /// Whether `focus` rests on `stop`, a map or a choice being one stop
    /// whichever of its parts holds it.
    pub(super) fn same_stop(&self, stop: Target, focus: Target) -> bool {
        match (stop, focus) {
            (Target::Nav(_), Target::Nav(_)) => true,
            (Target::Segment(row, _), Target::Segment(focused, _)) => row == focused,
            (Target::Swatch(_), Target::Swatch(_)) => true,
            (Target::MapScreen(_), Target::MapScreen(_)) => true,
            (Target::StepRow(_), Target::StepRow(_)) => true,
            (Target::Ring(RingPart::Offer(_)), Target::Ring(RingPart::Offer(_))) => true,
            (Target::Ring(RingPart::Slot(_)), Target::Ring(RingPart::Slot(_))) => true,
            (Target::Ring(RingPart::View(_)), Target::Ring(RingPart::View(_))) => true,
            _ => stop == focus,
        }
    }
}

/// Whether `target` is drawn in the scrolled content, not in the title bar,
/// the rail, the header, the status line or a sheet over them.
pub(super) fn in_content(target: Target) -> bool {
    let around = matches!(
        target,
        Target::Back | Target::Search | Target::Nav(_) | Target::Fold(_) | Target::Crumb(_)
            | Target::GuardKeep | Target::GuardRevert | Target::TrialKeep | Target::StatusAction
            | Target::HeaderAction | Target::Done
    );
    !around && !in_sheet(target)
}
