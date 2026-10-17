//! The status line at the foot of the content: "Saved", or the last thing a
//! change said ("Undid Thickness to 40. 1 change was skipped: it was changed
//! since."), with Undo after it for 5 s when the change offers one. While a
//! change waits to be kept it counts down instead, with Keep, filled with the
//! accent, and Revert; while the taskbar's trial runs, its countdown and Keep
//! follow the person to every page (`trial_line`).

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::target::Target;
use super::taskbar_page::TaskbarState;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, button_width, draw_button, draw_focus_ring};
use crate::ui::copy::Phrase;

/// How long a line offers its Undo.
pub(in crate::ui) const ACTION_LASTS: Duration = Duration::from_secs(5);

/// What the status line says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct Status {
    pub(in crate::ui) words: Phrase,
    /// The history step its Undo walks back, while it offers one.
    undo: Option<u64>,
    shown_at: Instant,
    /// A change waiting to be kept, and the seconds before it reverts.
    pub(in crate::ui) guard: Option<(Phrase, u32)>,
}

impl Status {
    pub(in crate::ui) fn new(words: Phrase, undo: Option<u64>, now: Instant) -> Status {
        Status {
            words,
            undo,
            shown_at: now,
            guard: None,
        }
    }

    /// The step its Undo walks back, while it offers one.
    pub(in crate::ui) fn undo_step(&self) -> Option<u64> {
        self.undo
    }

    /// Take the Undo away: a change since made it about something else.
    pub(in crate::ui) fn drop_undo(&mut self) -> bool {
        self.undo.take().is_some()
    }

    /// Whether it was said in the last moments, so it shows even over the
    /// taskbar trial's countdown.
    pub(in crate::ui) fn fresh(&self, now: Instant) -> bool {
        now < self.shown_at + ACTION_LASTS
    }

    /// Take the Undo away once its time is up. Returns whether it went.
    pub(in crate::ui) fn expire(&mut self, now: Instant) -> bool {
        let gone = self.undo.is_some() && now >= self.shown_at + ACTION_LASTS;
        if gone {
            self.undo = None;
        }
        gone
    }
}

impl SettingsView {
    /// Say `words` on the status line, with an Undo after it that walks back
    /// the history step `undo` names.
    pub fn announce(&mut self, words: Phrase, undo: Option<u64>, now: Instant) {
        self.status = Some(Status::new(words, undo, now));
    }

    /// A change was made since the status line spoke: its Undo goes, its words stay.
    pub fn drop_status_action(&mut self) -> bool {
        self.status.as_mut().is_some_and(Status::drop_undo)
    }

    /// The status line's Undo has had its time: it goes.
    pub fn expire_status_action(&mut self, now: Instant) -> bool {
        self.status
            .as_mut()
            .is_some_and(|status| status.expire(now))
    }

    /// Draw the status line in `bounds`.
    pub(in crate::ui) fn draw_status(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        if let Some(guard) = self.status.as_ref().and_then(|status| status.guard.clone()) {
            return self.draw_guard_line(context, palette, bounds, guard);
        }
        if let TaskbarState::Trial { seconds, updated } = self.model.taskbar.state {
            let said = self.status.as_ref().filter(|status| status.fresh(Instant::now()));
            let said = said.map(|status| (status.words.render(self.catalog), status.undo.is_some()));
            return self.draw_trial_line(context, palette, bounds, (seconds, updated), said);
        }
        context.fill_rect(bounds, palette.surface_base)?;
        let rule = LogicalRect {
            bottom: bounds.top + context.dpi_scale().device_pixel(),
            ..bounds
        };
        context.fill_rect(rule, palette.stroke_subtle)?;
        let (text, undo) = match &self.status {
            Some(status) => (status.words.render(self.catalog), status.undo.is_some()),
            // Nothing is saved before `settings.ini` exists.
            None if !self.model.settings_file_exists => (String::new(), false),
            None => (self.catalog.text(copy::SAVED).to_owned(), false),
        };
        let undo_label = self.catalog.text(copy::UNDO);
        let left = bounds.left + 32.0;
        let mut right = bounds.right - 32.0;
        if undo {
            let width = button_width(context, undo_label, true);
            let button = LogicalRect {
                left: right - width,
                top: bounds.top + 8.0,
                right,
                bottom: bounds.bottom - 8.0,
            };
            let state = ButtonState {
                hovered: self.hover == Some(Target::StatusAction),
                pressed: self.pressed == Some(Target::StatusAction),
                small: true,
                ..ButtonState::default()
            };
            draw_button(
                context,
                palette,
                self.style,
                button,
                undo_label,
                ButtonKind::Plain,
                state,
            )?;
            self.hits.push((button, Target::StatusAction));
            right = button.left - 8.0;
        }
        let line = LogicalRect {
            left,
            right: right.max(left),
            ..bounds
        };
        context.draw_text(
            &text,
            TextStyle::Caption,
            line,
            palette.text_secondary,
            TextAlignment::Leading,
        )
    }
}

impl SettingsView {
    /// Draw the countdown of the change `label`, `seconds` left, in `bounds`.
    pub(in crate::ui) fn draw_guard_line(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        (label, seconds): (Phrase, u32),
    ) -> Result<(), RenderError> {
        context.fill_rect(bounds, palette.surface_control)?;
        let rule = LogicalRect {
            bottom: bounds.top + context.dpi_scale().device_pixel(),
            ..bounds
        };
        context.fill_rect(rule, palette.stroke_subtle)?;
        let mut right = bounds.right - 32.0;
        for (key, target, kind) in [
            (copy::GUARD_REVERT, Target::GuardRevert, ButtonKind::Plain),
            (copy::GUARD_KEEP, Target::GuardKeep, ButtonKind::Accent),
        ] {
            let word = self.catalog.text(key);
            let width = button_width(context, word, true);
            let button = LogicalRect {
                left: right - width,
                top: bounds.top + 8.0,
                right,
                bottom: bounds.bottom - 8.0,
            };
            let state = ButtonState {
                hovered: self.hover == Some(target),
                pressed: self.pressed == Some(target),
                small: true,
                ..ButtonState::default()
            };
            draw_button(context, palette, self.style, button, word, kind, state)?;
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, button, 4.0)?;
            }
            self.hits.push((button, target));
            right = button.left - 8.0;
        }
        let question = self.catalog.fill(copy::GUARD_LINE, [&seconds.to_string()]);
        let left = bounds.left + 32.0;
        let question_width = context.measure_text(&question, TextStyle::Body).width.ceil();
        context.draw_text(
            &question,
            TextStyle::Body,
            LogicalRect {
                left,
                right: right.max(left),
                ..bounds
            },
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        let after = left + question_width + 12.0;
        context.draw_text(
            &label.render(self.catalog),
            TextStyle::Caption,
            LogicalRect {
                left: after.min(right),
                right: right.max(after.min(right)),
                ..bounds
            },
            palette.text_secondary,
            TextAlignment::Leading,
        )
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ACTION_LASTS, Status};
    use crate::config::BarStyle;
    use crate::ui::copy::Phrase;
    use crate::ui::settings::outcome::SettingsAction;
    use crate::ui::settings::target::Target;
    use crate::ui::settings::{SettingsView, test_model};
    use std::time::Instant;

    #[test]
    fn a_lines_undo_goes_once_its_time_is_up() {
        let now = Instant::now();
        let mut status = Status::new(Phrase::new(crate::ui::settings::copy::SAVED), Some(4), now);
        assert!(!status.expire(now));
        assert_eq!(status.undo_step(), Some(4));
        assert!(status.expire(now + ACTION_LASTS));
        assert_eq!(status.undo_step(), None);
        assert!(!status.expire(now + ACTION_LASTS * 2));
    }

    #[test]
    fn the_status_undo_walks_back_only_its_own_step_and_nothing_once_dropped() {
        let english = crate::locale::Catalog::english();
        let mut view = SettingsView::new(test_model::model(), BarStyle::Premium, english);
        let now = Instant::now();
        view.announce(Phrase::new(crate::ui::settings::copy::SAVED), Some(7), now);
        let outcome = view.activate(Target::StatusAction, now);
        assert_eq!(outcome.action, SettingsAction::UndoStep(7));
        assert!(view.drop_status_action());
        let outcome = view.activate(Target::StatusAction, now);
        assert_eq!(outcome.action, SettingsAction::None);
    }

    #[test]
    fn a_later_change_takes_the_undo_away() {
        let now = Instant::now();
        let mut status = Status::new(Phrase::new(crate::ui::settings::copy::SAVED), Some(4), now);
        assert!(status.drop_undo());
        assert_eq!(status.undo_step(), None);
        assert!(!status.drop_undo());
    }
}
