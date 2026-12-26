//! Where the focus rests once a search result opened its row: on the first
//! control the row draws, whatever the row holds. The frame that shows the
//! row finds it, so a control that is dimmed or not there is passed over.

#[cfg(test)]
mod landing_tests;

// -- Crate Imports --
use super::SettingsView;
use super::rows::RowId;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, RenderContext};

impl SettingsView {
    /// Draw the content, again when a search result's row takes the focus,
    /// so its ring is on the first frame that shows the row.
    pub(super) fn draw_content_landing(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let before = self.hits.len();
        self.draw_content(context, palette)?;
        let Some(row) = self.landing.take() else {
            return Ok(());
        };
        let landed = self.focus.is_some_and(|focus| self.hits[before..].iter().any(|(_, target)| *target == focus));
        let Some(first) = self.first_control(row, before).filter(|_| !landed) else {
            return Ok(());
        };
        self.focus = Some(first);
        self.focus_visible = true;
        self.hits.truncate(before);
        self.draw_content(context, palette)
    }

    /// The control the focus comes to first on row `row`, the topmost then
    /// the leftmost, among what the content drew after the first `before`
    /// hits. What only speaks of the row (its info button, its links, its
    /// lock, its reset) is no control of it.
    fn first_control(&self, row: RowId, before: usize) -> Option<Target> {
        let by = self.regions().viewport.top - self.scroll;
        let bounds = self.layout.row(row)?.bounds;
        let (top, bottom) = (bounds.top + by, bounds.bottom + by);
        self.hits[before..]
            .iter()
            .filter(|(at, target)| {
                let middle = (at.top + at.bottom) / 2.0;
                (top..=bottom).contains(&middle) && self.is_focus_stop(*target) && !beside_the_control(*target)
            })
            .min_by(|(a, _), (b, _)| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left)))
            .map(|(_, target)| *target)
    }
}

/// Whether `target` goes with a row's words, not with its control.
fn beside_the_control(target: Target) -> bool {
    matches!(
        target,
        Target::Info(_) | Target::LockOpen(_) | Target::Link(..) | Target::Reset(_) | Target::GoToScreens(_) | Target::Scrollbar
    )
}
