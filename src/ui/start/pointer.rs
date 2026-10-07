//! Start's pointer: hover follows the pointer (and in Results moves the one
//! selection the keys move too), a click is a press and a release on the same
//! control, a press outside the open power menu closes it, and the wheel flips
//! one page per notch on Home or scrolls the results. Hit-testing reads what
//! was drawn last frame.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::catalog::ResultLine;
use super::geometry::{RESULTS_PADDING, StartGeometry};
use super::{Start, StartButton, StartOutcome, StartPointerEvent, Target};
use crate::render::LogicalPoint;

/// One wheel notch flips one page, then the wheel rests this long.
const WHEEL_PAGE_LOCK: Duration = Duration::from_millis(300);
/// Rows one wheel notch scrolls the results.
const WHEEL_ROWS: f32 = 3.0;

impl Start {
    /// Fold one pointer event into Start.
    pub fn on_pointer(&mut self, event: StartPointerEvent) -> StartOutcome {
        if self.closing {
            return StartOutcome::unchanged();
        }
        let before = (self.hover, self.pressed, self.selected, self.scroll);
        let mut outcome = StartOutcome::unchanged();
        match event {
            StartPointerEvent::Moved { position } => self.hover_at(position),
            StartPointerEvent::Exited => self.hover = None,
            StartPointerEvent::CaptureLost => {
                self.pressed = None;
                self.press_began = None;
                self.hover = None;
            }
            StartPointerEvent::Pressed { position, button } => {
                let hit = self.hit_test(position);
                let in_menu = matches!(
                    hit,
                    Some(
                        Target::MenuRow(_) | Target::ConfirmYes | Target::ConfirmNo | Target::Power
                    )
                );
                if self.power_menu_open && !in_menu {
                    self.power_menu_open = false;
                    self.confirm = None;
                    self.motion.menu_changed();
                    outcome.redraw = true;
                    self.pressed = None;
                } else if button != StartButton::Secondary {
                    self.pressed = hit;
                    self.press_began = Some(Instant::now());
                }
            }
            StartPointerEvent::Released { position, button } => {
                let hit = self.hit_test(position);
                let pressed = self.pressed.take();
                let began = self.press_began.take().unwrap_or_else(Instant::now);
                let clicks = match hit {
                    Some(Target::Tile(_)) => button != StartButton::Secondary,
                    _ => button == StartButton::Primary,
                };
                if clicks && hit.is_some() && hit == pressed {
                    if let Some(target) = hit {
                        outcome = self.activate_target(target, began);
                    }
                }
            }
            StartPointerEvent::Wheel { delta } => outcome = self.wheel(delta),
        }
        let after = (self.hover, self.pressed, self.selected, self.scroll);
        if before != after {
            outcome.redraw = true;
            if self.power_menu_open {
                self.motion.menu_repaint();
            }
            if self.style == crate::config::BarStyle::Console {
                self.motion.page_changed_in_place();
            }
        }
        outcome
    }

    fn hover_at(&mut self, position: LogicalPoint) {
        self.hover = self.hit_test(position);
        if let Some(Target::Row(index)) = self.hover {
            let confirming_elsewhere = self.confirm.is_some() && self.selected != Some(index);
            if !confirming_elsewhere {
                self.selected = Some(index);
            }
        }
    }

    /// The control under `position` in the last frame. The last one drawn
    /// wins, so the power menu above the page answers first.
    fn hit_test(&self, position: LogicalPoint) -> Option<Target> {
        self.hits
            .iter()
            .rev()
            .find(|(bounds, _)| bounds.contains(position))
            .map(|(_, target)| *target)
    }

    fn wheel(&mut self, delta: i32) -> StartOutcome {
        if self.in_results() {
            let notches = delta as f32 / 120.0;
            self.scroll = (self.scroll - notches * WHEEL_ROWS * super::catalog::ROW_HEIGHT)
                .clamp(0.0, self.maximum_scroll());
            return StartOutcome::redraw(false);
        }
        let now = Instant::now();
        if self
            .last_wheel
            .is_some_and(|last| now < last + WHEEL_PAGE_LOCK)
            || delta == 0
        {
            return StartOutcome::unchanged();
        }
        self.last_wheel = Some(now);
        self.flip_page(if delta < 0 { 1 } else { -1 })
    }

    /// The total height of the results lines.
    pub(super) fn content_height(&self) -> f32 {
        self.lines.iter().map(ResultLine::height).sum::<f32>()
            + self.confirm.as_ref().map_or(0.0, |_| {
                super::catalog::CONFIRM_ROW_HEIGHT - super::catalog::ROW_HEIGHT
            })
    }

    /// The furthest the results scroll.
    pub(super) fn maximum_scroll(&self) -> f32 {
        let viewport = StartGeometry::of(self.size).results.height() - RESULTS_PADDING;
        (self.content_height() - viewport).max(0.0)
    }

    /// Scroll so the selected line is fully in view.
    pub(super) fn scroll_selection_into_view(&mut self) {
        let Some(selected) = self.selected else {
            return;
        };
        let top: f32 = self.lines[..selected].iter().map(ResultLine::height).sum();
        let height = self.lines[selected].height()
            + self.confirm.as_ref().map_or(0.0, |_| {
                super::catalog::CONFIRM_ROW_HEIGHT - super::catalog::ROW_HEIGHT
            });
        let viewport = StartGeometry::of(self.size).results.height() - RESULTS_PADDING;
        if top < self.scroll {
            self.scroll = top;
        } else if top + height > self.scroll + viewport {
            self.scroll = top + height - viewport;
        }
        self.scroll = self.scroll.clamp(0.0, self.maximum_scroll());
    }
}
