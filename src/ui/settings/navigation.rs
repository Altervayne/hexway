//! Moving between places in the settings window, and Back and Forward over
//! them. Every page change is a step; so is opening a search result (after
//! the results themselves) and opening a record; walking the rail with Up
//! and Down is one step. Leaving a step keeps its scroll and focus, and
//! going back to it puts both back. Back applies a field being typed in
//! first and stops when that is refused, cancels an inline confirm, stops a
//! recording, and never discards a draft: while one is open, the editor's
//! open record stays as it is.

// Submodules.
#[cfg(test)]
mod history_steps_tests;
#[cfg(test)]
mod navigation_draw_tests;
#[cfg(test)]
mod navigation_tests;
#[cfg(test)]
mod search_landing_tests;

// -- Crate Imports --
use super::SettingsView;
use super::history::{Record, Step};
use super::model::SettingsModel;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::pages::Page;
use super::rail_items::walk_order;
use super::target::Target;
use crate::ui::controls::TextEdit;

impl SettingsView {
    /// Show `page`, from its top, the focus on its rail item: a step.
    pub fn go_to(&mut self, page: Page) {
        let _ = self.navigate(page, Some(Target::Nav(page)));
    }

    /// Take a step to `page`, the focus on `focus`. The window's first step is
    /// replaced until the person first acts in it, so it opens with no Back.
    /// Returns what a slider let go of asks, when one was held.
    pub(in crate::ui) fn navigate(&mut self, page: Page, focus: Option<Target>) -> Option<SettingsOutcome> {
        let released = self.cancel_drags();
        self.keep_step();
        self.show_page(page);
        self.focus = focus;
        let step = Step {
            screen: self.selected.clone(),
            ..Step::page(page, focus)
        };
        if self.fresh {
            self.history.restart(step);
        } else {
            self.history.push(step);
        }
        released
    }

    /// Let go of whatever the pointer holds before the page changes: a band
    /// chip, the crop, the scroll thumb, a colour slider. Nothing is written;
    /// a slider hands back the colours as they are.
    fn cancel_drags(&mut self) -> Option<SettingsOutcome> {
        self.band_drag = None;
        self.pressed = None;
        let _ = self.crop_cancel();
        self.seed_cancel()
    }

    /// Show `page` from its top, with nothing open on it and no search.
    fn show_page(&mut self, page: Page) {
        self.page = page;
        self.scroll = 0.0;
        self.search = TextEdit::default();
        self.search_hits.clear();
        self.field = None;
        self.confirm = None;
        self.sheet = None;
        self.band_menu = false;
        self.note = None;
        self.swap = None;
        self.pending_row = None;
        self.anchor = None;
        self.rail_reveal = true;
    }

    /// Keep how the step shown is left: its scroll, its focus, its open
    /// record and screen. Results typed since the step are not it.
    pub(in crate::ui) fn keep_step(&mut self) {
        if self.unopened_results() {
            return;
        }
        let record = self.record_here();
        let (scroll, focus, screen) = (self.scroll_without_sheet(), self.focus, self.selected.clone());
        let current = self.history.current_mut();
        current.scroll = scroll;
        current.focus = focus;
        current.record = record;
        current.screen = screen;
        self.history.collapse();
    }

    /// The record open on the page shown.
    pub(in crate::ui) fn record_here(&self) -> Option<Record> {
        let view = &self.model.editor.view;
        match self.page {
            Page::Commands => view.selected.clone().map(Record::Routine),
            Page::Hives => view.hive.clone().map(Record::Hive),
            _ => None,
        }
    }

    /// Whether search results show that no step holds: typing is never one.
    pub(in crate::ui) fn unopened_results(&self) -> bool {
        let query = self.search.text().trim();
        !query.is_empty() && query != self.history.current().query.trim()
    }

    /// Whether Back has somewhere to go.
    pub(in crate::ui) fn can_go_back(&self) -> bool {
        let model = &self.model;
        self.unopened_results() || self.history.can_go_back(|step| gone(model, step))
    }

    /// Back: unopened results clear and the step under them shows again;
    /// else the step before, where it still exists.
    pub fn go_back(&mut self) -> SettingsOutcome {
        self.walk_history(false)
    }

    /// Forward: the step after, where it still exists.
    pub fn go_forward(&mut self) -> SettingsOutcome {
        self.walk_history(true)
    }

    fn walk_history(&mut self, forward: bool) -> SettingsOutcome {
        let released = self.cancel_drags();
        let recording = self.capture.take().is_some();
        let typed = self.field.as_ref().and_then(|field| field.row);
        let applied = self.leave_field();
        if typed.is_some_and(|row| self.note.as_ref().is_some_and(|(noted, _)| *noted == row)) {
            return applied.unwrap_or_else(|| SettingsOutcome::redraw(true));
        }
        self.confirm = None;
        let step = if !forward && self.unopened_results() {
            Some(self.history.current().clone())
        } else {
            self.keep_step();
            let model = &self.model;
            let moved = match forward {
                false => self.history.back(|step| gone(model, step)),
                true => self.history.forward(|step| gone(model, step)),
            };
            moved.cloned()
        };
        if let Some(step) = step {
            self.restore(step);
        }
        match (applied, recording) {
            (Some(outcome), _) => SettingsOutcome { redraw: true, ..outcome },
            (None, true) => SettingsOutcome::action(SettingsAction::CaptureEnded),
            (None, false) => released.unwrap_or(SettingsOutcome::redraw(true)),
        }
    }

    /// Show `step` as it was left.
    fn restore(&mut self, step: Step) {
        self.show_page(step.page);
        if !step.query.is_empty() {
            self.search = TextEdit::with_text(&step.query);
            self.search_hits = self.find(&step.query);
        }
        self.scroll = step.scroll;
        self.focus = step.focus;
        if step.screen.is_some() {
            self.selected = step.screen;
        }
        if self.model.editor.view.draft.is_some() {
            return;
        }
        match (step.page, step.record) {
            (Page::Commands, Some(Record::Routine(section))) => self.open_record(&section),
            (Page::Commands, None) => self.model.editor.view.selected = None,
            (Page::Hives, record) => {
                self.model.editor.view.hive = record.and_then(|record| match record {
                    Record::Hive(id) => Some(id),
                    Record::Routine(_) => None,
                });
            }
            _ => {}
        }
    }

    /// Up or Down on the rail: the next page or subpage, one step however
    /// far the walk goes.
    pub(in crate::ui) fn walk_rail(&mut self, down: bool) -> SettingsOutcome {
        let order = walk_order(&self.rail_pages());
        let Some(at) = order.iter().position(|page| *page == self.page) else {
            return SettingsOutcome::unchanged();
        };
        let next = if down {
            order[(at + 1).min(order.len() - 1)]
        } else {
            order[at.saturating_sub(1)]
        };
        if next == self.page && !self.unopened_results() {
            return SettingsOutcome::unchanged();
        }
        let released = self.cancel_drags();
        self.keep_step();
        self.show_page(next);
        self.focus = Some(Target::Nav(next));
        self.history.walk(Step::page(next, self.focus));
        released.unwrap_or(SettingsOutcome::redraw(true))
    }

    /// A record was opened from its list: a step to it, left as it is.
    pub(in crate::ui) fn step_to_record(&mut self, before: Option<Record>) {
        let record = self.record_here();
        if record.is_none() || record == before {
            return;
        }
        self.history.current_mut().record = before;
        self.history.push(Step {
            record,
            ..Step::page(self.page, self.focus)
        });
    }
}

/// Whether `step`'s place no longer exists: Get started once done, a record
/// deleted or renamed.
fn gone(model: &SettingsModel, step: &Step) -> bool {
    let record_gone = match &step.record {
        Some(Record::Routine(section)) => !model.editor.items().any(|item| item.section == *section),
        Some(Record::Hive(id)) => !model.hives.iter().any(|hive| hive.id == *id),
        None => false,
    };
    record_gone || (step.page == Page::GetStarted && !model.get_started)
}
