//! Edit mode's ends: Start hiding, which settles a drag and a name being typed,
//! entering edit mode, and leaving it, which drops the empty pages.

// -- Crate Imports --
use super::super::{Start, StartAction, StartOutcome};
use crate::config::LayoutEdit;

impl Start {
    /// Start is hiding: a drag ends where it is (a tab its hold showed shows
    /// back), menus close, a name being typed is kept, and edit mode ends.
    /// Returns what that asks for.
    pub fn on_hide(&mut self) -> Vec<StartAction> {
        self.arrange.press = None;
        if let Some((panel, tab)) = self.arrange.drag.take().and_then(|drag| drag.switched_from) {
            self.show_tab_again(&panel, tab);
        }
        self.arrange.tab_drag = None;
        self.arrange.side_drag = None;
        self.arrange.flight = None;
        self.arrange.menu = None;
        let mut actions: Vec<StartAction> = self.commit_name().into_iter().collect();
        actions.extend(self.end_editing().map(StartAction::Edit));
        actions
    }

    /// The edit that leaving edit mode makes, if any: the empty pages go.
    pub fn end_editing(&mut self) -> Option<LayoutEdit> {
        if !self.arrange.editing {
            return None;
        }
        self.arrange.editing = false;
        self.arrange.selection.clear();
        self.focus_off_label();
        let empty = self
            .layout
            .pages
            .iter()
            .any(|page| page.items.is_empty() && page.name.is_none());
        (empty && self.layout.pages.len() > 1).then_some(LayoutEdit::DropEmptyPages { keep: None })
    }

    /// Enter edit mode.
    pub fn enter_edit_mode(&mut self) -> StartOutcome {
        if self.arrange.editing {
            return StartOutcome::unchanged();
        }
        self.arrange.editing = true;
        self.arrange.all_apps = None;
        self.arrange.menu = None;
        self.motion.page_changed_in_place();
        StartOutcome::redraw(true)
    }

    /// Leave edit mode, keeping a name being typed; empty pages go.
    pub(in crate::ui::start) fn leave_edit_mode(&mut self) -> StartOutcome {
        let committed = self.commit_name();
        self.motion.page_changed_in_place();
        if let Some(action) = committed {
            self.arrange.editing = false;
            self.focus_off_label();
            return StartOutcome::action(action);
        }
        match self.end_editing() {
            Some(edit) => StartOutcome::action(StartAction::Edit(edit)),
            None => StartOutcome::redraw(true),
        }
    }
}
