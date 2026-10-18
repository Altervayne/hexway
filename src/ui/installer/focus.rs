//! Tab and Shift+Tab in the installer's window: the controls in the order
//! they read, the body's first, then the language switch as one stop, then
//! the footer's buttons; only a confirm's two answers while it asks. A
//! control the body hides under the caption or the footer comes into view.

// -- Crate Imports --
use super::InstallerView;
use super::footer::language_choices;
use super::input::{IN_VIEW_MARGIN, InstallerOutcome};
use super::target::{ButtonId, Target};

impl InstallerView {
    /// Tab: the next control, or the one before; only the confirm's two
    /// answers while it asks. A control the body hides comes into view.
    pub(super) fn move_focus(&mut self, forward: bool) -> InstallerOutcome {
        let order = self.focus_order();
        if order.is_empty() {
            return InstallerOutcome::redraw(false);
        }
        let at = self.focus.and_then(|focus| order.iter().position(|target| same_stop(*target, focus)));
        let next = match (at, forward) {
            (None, true) => 0,
            (None, false) => order.len() - 1,
            (Some(at), true) => (at + 1) % order.len(),
            (Some(at), false) => (at + order.len() - 1) % order.len(),
        };
        self.focus = Some(order[next]);
        self.focus_visible = true;
        self.bring_into_view(order[next]);
        InstallerOutcome::redraw(true)
    }

    /// The controls Tab walks, in the order they read.
    fn focus_order(&self) -> Vec<Target> {
        if self.confirm.is_some() {
            return vec![Target::ConfirmYes, Target::ConfirmNo];
        }
        // A check line answers on its box and across the line: one stop.
        let mut order: Vec<Target> = Vec::new();
        for target in self.hits.iter().map(|(_, target)| *target).filter(|target| target.in_body()) {
            if !order.contains(&target) {
                order.push(target);
            }
        }
        let chosen = language_choices().iter().position(|(tag, _)| *tag == self.catalog.tag()).unwrap_or(0);
        if self.hits.iter().any(|(_, target)| matches!(target, Target::Language(_))) {
            order.push(Target::Language(chosen));
        }
        order.extend(self.hits.iter().map(|(_, target)| *target).filter(|target| matches!(target, Target::Button(_))));
        order
    }

    /// Whether a key may act on `target`: a footer button the page shows
    /// enabled, a confirm's answer while it asks, a body control or the
    /// language switch the last frame drew.
    pub(super) fn can_act(&self, target: Target) -> bool {
        match target {
            Target::Minimize | Target::Close => true,
            Target::ConfirmYes | Target::ConfirmNo => self.confirm.is_some(),
            Target::Button(id) => self.button_enabled(id),
            Target::Language(_) => self.hits.iter().any(|(_, hit)| matches!(hit, Target::Language(_))),
            _ => self.hits.iter().any(|(_, hit)| *hit == target),
        }
    }

    /// Whether the page shows button `id`, enabled.
    fn button_enabled(&self, id: ButtonId) -> bool {
        self.spec().buttons.iter().any(|button| button.id == id && !button.disabled)
    }

    /// The same page with new facts: a focused button it now disables loses
    /// the focus, and a confirm such a button opened closes.
    pub(super) fn settle_on_disabled(&mut self) {
        if let Some((id, _)) = self.confirm
            && !self.button_enabled(id.opened_by())
        {
            self.confirm = None;
            self.focus = None;
        }
        if let Some(Target::Button(id)) = self.focus
            && !self.button_enabled(id)
        {
            self.focus = None;
            self.focus_visible = false;
        }
    }

    /// Scroll so `target`, when the body holds it, shows whole.
    fn bring_into_view(&mut self, target: Target) {
        if !target.in_body() {
            return;
        }
        let Some(bounds) = self.box_of(target) else {
            return;
        };
        if bounds.top < self.body.top + IN_VIEW_MARGIN {
            self.scroll -= self.body.top + IN_VIEW_MARGIN - bounds.top;
        } else if bounds.bottom > self.body.bottom - IN_VIEW_MARGIN {
            self.scroll += bounds.bottom - (self.body.bottom - IN_VIEW_MARGIN);
        }
        self.scroll = self.scroll.clamp(0.0, self.scroll_limit()).round();
    }
}

/// Whether two targets are one stop of the focus: the language switch is
/// one, whichever language it shows.
fn same_stop(first: Target, second: Target) -> bool {
    matches!((first, second), (Target::Language(_), Target::Language(_))) || first == second
}
