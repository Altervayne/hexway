//! The pointer in the history window beyond a click on a control: a press
//! in the search puts the caret where it lands, a drag selects, a second press
//! takes a word; the clipboard's text is typed into the search; a press
//! leaves the focus on a stop of the Tab order; the wheel scrolls the list
//! and closes the context menu.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::outcome::SettingsOutcome;
use super::target::Target;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::controls::pasted_line;
use crate::ui::converter::{TrackPress, dragged_scroll, paged_scroll, press_on_track, thumb_span};
use crate::ui::module_history::WindowTarget;
use crate::ui::status::RowBoxes;

impl SettingsView {
    /// The clipboard's text, its lines joined by spaces, typed into the
    /// search.
    pub(super) fn modules_paste(&mut self, text: &str) -> SettingsOutcome {
        if self.modules_focus() != Some(WindowTarget::Search) {
            return SettingsOutcome::unchanged();
        }
        let outcome = self.modules_search_edit(|edit| edit.insert(&pasted_line(text)));
        self.modules_flush_view_change();
        outcome
    }

    /// Where the scroll track lay at the last frame.
    fn modules_track(&self) -> Option<LogicalRect> {
        let wanted = Target::ModulesHistory(WindowTarget::Track);
        self.hits.iter().find(|(_, target)| *target == wanted).map(|(bounds, _)| *bounds)
    }

    /// A press at `position` on the scroll thumb takes it where it was
    /// grabbed; on its track it pages the list one viewport toward it.
    fn modules_thumb_press(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        let Some(Target::ModulesHistory(target @ (WindowTarget::Thumb | WindowTarget::Track))) = self.hit_at(position) else {
            return None;
        };
        let track = self.modules_track()?;
        let room = track.height();
        let state = self.modules.as_mut()?;
        let (scroll, limit) = (state.scrolled(room), (state.content_height() - room).max(0.0));
        let press = press_on_track(room, scroll, limit, position.y - track.top)?;
        match press {
            TrackPress::Grab(offset) => state.thumb_grab = offset,
            TrackPress::Page(forward) => {
                state.scroll_by(paged_scroll(scroll, limit, room, forward) - scroll, room);
            }
        }
        self.fresh = false;
        self.focus_visible = false;
        self.pressed = Some(Target::ModulesHistory(target));
        self.hover = None;
        Some(SettingsOutcome::redraw(true))
    }

    /// The pointer moved at `position` while the thumb is held: the list
    /// follows. `None` when no thumb is held.
    pub(super) fn modules_thumb_drag(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        if self.pressed != Some(Target::ModulesHistory(WindowTarget::Thumb)) {
            return None;
        }
        let track = self.modules_track()?;
        let room = track.height();
        let state = self.modules.as_mut()?;
        let limit = (state.content_height() - room).max(0.0);
        let (_, length) = thumb_span(room, 0.0, limit)?;
        let top = position.y - track.top - state.thumb_grab;
        let wanted = dragged_scroll(room, limit, length, top);
        let moved = state.scroll_by(wanted - state.scrolled(room), room);
        Some(SettingsOutcome::redraw(moved))
    }

    /// A press at `position` in the search: it takes the focus and the caret
    /// lands where the press did. `None` anywhere else.
    pub(super) fn modules_field_press(&mut self, position: LogicalPoint, shift: bool, now: Instant) -> Option<SettingsOutcome> {
        if let Some(outcome) = self.modules_thumb_press(position) {
            return Some(outcome);
        }
        if self.hit_at(position) != Some(Target::ModulesHistory(WindowTarget::Search)) {
            return None;
        }
        let target = Some(Target::ModulesHistory(WindowTarget::Search));
        if self.focus != target {
            self.focus = target;
            self.caret = None;
        }
        self.focus_visible = false;
        let state = self.modules.as_mut()?;
        let layout = state.search_layout.clone();
        let pointer = &mut self.text_pointer;
        state.edit_search(|edit| pointer.press(edit, layout.as_ref(), position, shift, now));
        self.caret_generation += 1;
        Some(SettingsOutcome::redraw(true))
    }

    /// The pointer moved while a press selects in the search.
    pub(super) fn modules_field_drag(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        let state = self.modules.as_mut()?;
        let layout = state.search_layout.clone();
        let pointer = &mut self.text_pointer;
        let changed = state.edit_search(|edit| pointer.drag(edit, layout.as_ref(), position));
        if changed {
            self.caret_generation += 1;
        }
        Some(SettingsOutcome::redraw(changed))
    }

    /// After a press: the focus rests on a stop of the Tab order, never on a
    /// row or a filter, so what is typed next still lands in the search.
    pub(super) fn modules_settle_press_focus(&mut self) {
        self.focus = match self.modules_focus() {
            Some(WindowTarget::Filter(_)) => Some(Target::ModulesHistory(WindowTarget::Rail)),
            Some(
                WindowTarget::Row(_)
                | WindowTarget::Action(..)
                | WindowTarget::Dead(_)
                | WindowTarget::Sheet
                | WindowTarget::SheetAct(_)
                | WindowTarget::SheetMore
                | WindowTarget::SheetRemove
                | WindowTarget::SheetDelete
                | WindowTarget::Toast
                | WindowTarget::Scrim
                | WindowTarget::SheetClose
                | WindowTarget::ColumnRemove
                | WindowTarget::ColumnDelete
                | WindowTarget::Menu
                | WindowTarget::MenuItem(_)
                | WindowTarget::MenuAway,
            ) => Some(Target::ModulesHistory(WindowTarget::List)),
            Some(WindowTarget::ViewChoice(_)) => Some(Target::ModulesHistory(WindowTarget::Toggle)),
            Some(WindowTarget::FormatChoice(_)) => Some(Target::ModulesHistory(WindowTarget::FormatSeg)),
            Some(WindowTarget::SearchClear) => Some(Target::ModulesHistory(WindowTarget::Search)),
            _ => self.focus,
        };
    }

    /// The wheel by `notches`, up when positive: it scrolls the list, unless
    /// the pointer is on the sheet. The
    /// rows move under a pointer at rest, so nothing stays hovered until it
    /// moves again.
    pub(super) fn modules_wheel(&mut self, notches: f32) -> SettingsOutcome {
        let viewport = self.modules_viewport();
        // The wheel closes the context menu, as Windows' does.
        let closed = self.modules.as_mut().is_some_and(|state| state.close_menu());
        // Over the sheet the list keeps its place.
        let over_sheet = matches!(
            self.hover,
            Some(Target::ModulesHistory(
                WindowTarget::Sheet
                    | WindowTarget::SheetAct(_)
                    | WindowTarget::SheetMore
                    | WindowTarget::SheetRemove
                    | WindowTarget::SheetDelete
                    | WindowTarget::SheetClose
                    | WindowTarget::ColumnRemove
                    | WindowTarget::ColumnDelete
            ))
        );
        if over_sheet {
            return SettingsOutcome::redraw(closed);
        }
        let moved = self.modules.as_mut().is_some_and(|state| state.scroll_by(-notches * RowBoxes::HEIGHT, viewport));
        if moved {
            self.hover = None;
        }
        SettingsOutcome::redraw(moved || closed)
    }
}
