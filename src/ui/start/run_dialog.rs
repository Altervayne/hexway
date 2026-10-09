//! The ask before a run. What is offered (the band, the commands, a routine's
//! run on its tile) comes from the application; when what is about to run
//! needs asking (it is not trusted on this machine, cannot be undone, or asks
//! every time) the application sends the ask and Start shows it as a dialog
//! inside its own panel, never a window that takes focus: every step in full,
//! then Run once and Trust, or Run all, and Cancel. Esc, a click outside it,
//! or Cancel runs nothing. A long list scrolls (the wheel, the arrows, Page
//! Up and Page Down) under buttons that stay put, and Trust is taken only
//! once every step has been in view. Like the inline confirm, it accepts only
//! an input that began 300 ms after it was first shown, and an Enter that was
//! down before then has to come up first.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::commands::{AskAnswer, CommandContent, RunAsk};
use super::confirm::Arming;
use super::target::Target;
use super::{Start, StartAction, StartKey, StartKeyEvent, StartOutcome, StartRun};
use crate::render::{LogicalRect, RenderContext};
use crate::ui::run_chip::RoutineProgress;

/// Wheel units a row of the list takes: three rows a notch.
const WHEEL_UNITS_PER_ROW: i32 = 40;
/// One line of why the ask asks.
pub(super) const INTRO_LINE_HEIGHT: f32 = 20.0;

/// What Start runs beside its tiles.
#[derive(Debug, Default)]
pub(super) struct RunState {
    pub(super) commands: CommandContent,
    /// The routine running, or the last one that stopped on a failure.
    pub(super) progress: Option<RoutineProgress>,
    pub(super) ask: Option<AskDialog>,
    /// How many chips the band showed at the last frame; the rest sit behind
    /// its "+N" chip.
    pub(super) band_shown: Option<usize>,
}

/// One row of the step list: its text, whether it is red, the step it
/// belongs to, and whether it starts that step (and so carries its number).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AskRow {
    pub(super) text: String,
    pub(super) critical: bool,
    pub(super) step: usize,
    pub(super) first: bool,
}

/// An open ask, and its layout once drawn.
#[derive(Debug)]
pub(super) struct AskDialog {
    pub(super) ask: RunAsk,
    /// Begins when the dialog is first shown.
    pub(super) arming: Option<Arming>,
    pub(super) rows: Vec<AskRow>,
    /// The first row in view, and how many rows the list shows at once.
    pub(super) scroll: usize,
    pub(super) shown_rows: usize,
    /// Every row has been in view.
    pub(super) seen_end: bool,
    /// Wheel units not yet worth a row, so a touchpad's small steps add up.
    pub(super) wheel_rest: i32,
    pub(super) bounds: LogicalRect,
    /// Its buttons, right to left: where, what, and their label.
    pub(super) buttons: Vec<(LogicalRect, Target, &'static str)>,
    /// The title as it fits.
    pub(super) title: String,
    /// Why it asks, a line each.
    pub(super) intro_lines: Vec<String>,
}

impl AskDialog {
    /// The room an intro on more than one line adds above the list.
    pub(super) fn intro_extra(&self) -> f32 {
        self.intro_lines.len().saturating_sub(1) as f32 * INTRO_LINE_HEIGHT
    }

    /// The furthest the list scrolls.
    pub(super) fn last_scroll(&self) -> usize {
        self.rows.len().saturating_sub(self.shown_rows)
    }

    /// Note that the rows in view have been seen.
    pub(super) fn note_seen(&mut self) {
        if !self.rows.is_empty() && self.scroll + self.shown_rows >= self.rows.len() {
            self.seen_end = true;
        }
    }

    /// Scroll by `rows`, kept in range. Reports whether it moved.
    pub(super) fn scroll_by(&mut self, rows: isize) -> bool {
        let next = (self.scroll as isize + rows).clamp(0, self.last_scroll() as isize) as usize;
        let moved = next != self.scroll;
        self.scroll = next;
        self.note_seen();
        moved
    }
}

impl Start {
    /// Ask before a run: the dialog opens over the page, and the answer comes
    /// back as `StartAction::Asked`.
    pub fn show_ask(&mut self, ask: RunAsk) -> StartOutcome {
        self.close_menu();
        self.confirm = None;
        self.power_menu_open = false;
        self.runs.ask = Some(AskDialog {
            ask,
            arming: None,
            rows: Vec::new(),
            scroll: 0,
            shown_rows: 1,
            seen_end: false,
            wheel_rest: 0,
            bounds: LogicalRect {
                left: 0.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            },
            buttons: Vec::new(),
            title: String::new(),
            intro_lines: Vec::new(),
        });
        self.motion.menu_changed();
        StartOutcome {
            redraw: true,
            action: StartAction::None,
            deadline: self.deadline(),
        }
    }

    /// Lay the ask out with the frame's text measure.
    pub(super) fn lay_out_ask(&mut self, context: &RenderContext<'_>) {
        self.lay_out_ask_with(&|text, style| context.measure_text(text, style).width);
    }

    /// A key while the ask is open: Enter runs once it has armed, Esc
    /// cancels, the arrows and Page Up and Page Down scroll the list,
    /// anything else waits.
    pub(super) fn ask_key(&mut self, event: StartKeyEvent, now: Instant) -> StartOutcome {
        let Some(dialog) = self.runs.ask.as_mut() else {
            return StartOutcome::unchanged();
        };
        let page = dialog.shown_rows.saturating_sub(1).max(1) as isize;
        let scroll = match event {
            StartKeyEvent::Pressed {
                key: StartKey::Escape,
                ..
            } => return self.cancel_ask(),
            StartKeyEvent::Pressed {
                key: StartKey::Enter,
                repeat,
                ..
            } => {
                self.enter_down = true;
                if let Some(arming) = dialog.arming.as_mut() {
                    arming.enter_pressed(now);
                }
                if repeat {
                    return StartOutcome::unchanged();
                }
                return self.answer_ask(AskAnswer::RunOnce, now);
            }
            StartKeyEvent::Released(StartKey::Enter) => {
                self.enter_down = false;
                let changed = dialog.arming.as_mut().is_some_and(Arming::enter_released);
                return StartOutcome {
                    redraw: changed,
                    action: StartAction::None,
                    deadline: self.deadline(),
                };
            }
            StartKeyEvent::Pressed { key, .. } => match key {
                StartKey::Up => -1,
                StartKey::Down => 1,
                StartKey::PageUp => -page,
                StartKey::PageDown => page,
                StartKey::Home => isize::MIN / 2,
                StartKey::End => isize::MAX / 2,
                _ => return StartOutcome::unchanged(),
            },
            _ => return StartOutcome::unchanged(),
        };
        self.scroll_ask(scroll)
    }

    /// Scroll the ask's list by `delta` wheel units, keeping what is not yet
    /// a whole row for the next.
    pub(super) fn wheel_ask(&mut self, delta: i32) -> StartOutcome {
        let rows = self.runs.ask.as_mut().map_or(0, |dialog| {
            dialog.wheel_rest += delta;
            let rows = dialog.wheel_rest / WHEEL_UNITS_PER_ROW;
            dialog.wheel_rest -= rows * WHEEL_UNITS_PER_ROW;
            rows
        });
        self.scroll_ask(-(rows as isize))
    }

    /// Scroll the ask's list by `rows`.
    pub(super) fn scroll_ask(&mut self, rows: isize) -> StartOutcome {
        let moved = self
            .runs
            .ask
            .as_mut()
            .is_some_and(|dialog| dialog.scroll_by(rows));
        if moved {
            self.motion.menu_repaint();
        }
        StartOutcome::redraw(moved)
    }

    /// Answer the ask, if the input that began at `began` began after it
    /// armed. Trust is taken only once every step has been in view.
    pub(super) fn answer_ask(&mut self, answer: AskAnswer, began: Instant) -> StartOutcome {
        let Some(dialog) = self.runs.ask.as_ref() else {
            return StartOutcome::unchanged();
        };
        let armed = dialog
            .arming
            .as_ref()
            .is_some_and(|arming| arming.is_armed(began));
        let unread = answer == AskAnswer::Trust && !dialog.seen_end;
        if !armed || unread {
            return StartOutcome::unchanged();
        }
        let Some(dialog) = self.runs.ask.take() else {
            return StartOutcome::unchanged();
        };
        let answer = if dialog.ask.offers_trust {
            answer
        } else {
            AskAnswer::RunOnce
        };
        self.motion.menu_changed();
        StartOutcome::action(StartAction::Asked {
            ask: dialog.ask,
            answer,
        })
    }

    /// The run the ask on screen is for, if one is up.
    pub fn asked_run(&self) -> Option<&StartRun> {
        self.runs.ask.as_ref().map(|dialog| &dialog.ask.run)
    }

    /// Close the ask. Nothing runs; the application hears which run was
    /// cancelled.
    pub(super) fn cancel_ask(&mut self) -> StartOutcome {
        let Some(dialog) = self.runs.ask.take() else {
            return StartOutcome::unchanged();
        };
        self.motion.menu_changed();
        StartOutcome::action(StartAction::AskCancelled(dialog.ask.run))
    }
}
