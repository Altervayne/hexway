//! Move bar: chosen from the bar's menu, the bar waits to be dragged, said
//! on a chip by it with Cancel. A press on the bar picks it up, and the
//! press's own capture brings every move, the release and any other button
//! to the bar wherever the pointer goes; a ghost the bar's size shows on the
//! edge nearest the pointer of the screen under it, never an edge that leads
//! to another screen; the release puts the bar there as one settings step,
//! weighed like any settings change, swapping screens with the bar already
//! there. Plain Esc is registered only while the bar is dragged and let go
//! whichever way the drag ends; when another app holds Esc, the chip says to
//! use Cancel. Before the pickup, Cancel ends the mode, and so do 30 s with
//! no pickup and a change of displays. Nothing is polled. The steps are in
//! `move_steps`, the ghost in `move_bar_ghost`, the chip in `move_bar_chip`.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_spec::BarSpec;
use super::super::timers::MOVE_BAR_TIMER;
use super::move_steps::{MoveInput, MoveOutcome, MoveSession, MoveTarget};
use super::notice_window::NoticeWindow;
use crate::config::{BarKey, BarPart, BarWidth, EffectiveBar};
use crate::platform::{EscapeHotkey, MouseButton, MouseEvent, WindowHandle};
use crate::ui::settings_copy as copy;

/// How long the bar waits to be picked up.
const PICKUP_WAIT: Duration = Duration::from_secs(30);

/// A bar waiting to be moved, or being dragged.
pub(in crate::app::state) struct MoveBar {
    pub(super) bar: WindowHandle,
    /// The steps, holding plain Esc while they last.
    pub(super) session: MoveSession<EscapeHotkey>,
    /// The bar's thickness on a top or bottom edge, in DIPs, and its width
    /// class on a side, which its ghost takes on the edge it shows on.
    pub(super) thickness: f32,
    pub(super) width: BarWidth,
    pub(super) chip: Option<NoticeWindow>,
}

/// Whether a bar of `spec` can be moved: a dock and its top bar cannot.
pub(in crate::app::state) fn moves(spec: &BarSpec) -> bool {
    spec.part == BarPart::Whole
}

/// Whether the screen at `index`, the screens' bars being `screen_bars`, has a
/// dock and a top bar.
pub(in crate::app::state) fn keeps_its_bars(screen_bars: &[EffectiveBar], index: usize) -> bool {
    screen_bars.get(index).is_some_and(EffectiveBar::is_dock_form)
}

/// Whether a bar of the screen at `from` can be put down on the one at `to`.
pub(in crate::app::state) fn can_land(screen_bars: &[EffectiveBar], from: usize, to: usize) -> bool {
    ![from, to].into_iter().any(|index| keeps_its_bars(screen_bars, index))
}

impl AppState {
    /// Whether the bar's menu on `bar` offers Move bar: its screen can hold
    /// a setup, no line in `config.ini` sets its edge, and it is its screen's
    /// only bar: a dock and its top bar stay where they are.
    pub(in crate::app::state) fn can_move_bar(&self, bar: WindowHandle) -> bool {
        let Some(instance) = self.bars.iter().find(|instance| instance.handle == bar) else {
            return false;
        };
        let device = &instance.monitor_device_name;
        let identifiable = self.settings.screens.iter().any(|screen| {
            screen.monitor.device_name.eq_ignore_ascii_case(device) && screen.is_identifiable()
        });
        identifiable && moves(&instance.spec) && !self.edge_locked(device)
    }

    /// Whether the screen at `index` has a dock and a top bar, which no bar
    /// moves from or onto.
    pub(super) fn keeps_its_bars(&self, index: usize) -> bool {
        keeps_its_bars(&self.settings.effective.screen_bars, index)
    }

    /// Whether a line in `config.ini` sets the edge of the bar on the screen
    /// `device`, so no edit may move it.
    pub(in crate::app::state) fn edge_locked(&self, device: &str) -> bool {
        let effective = &self.settings.effective;
        effective.screen_lock(BarKey::Edge, device).is_some()
            || BarKey::Edge
                .singleton()
                .is_some_and(|key| effective.is_locked(key))
    }

    /// Let the person drag `bar` to another edge.
    pub(in crate::app::state) fn start_moving_bar(&mut self, bar: WindowHandle) {
        self.end_moving_bar();
        let Some(index) = self.bars.iter().position(|instance| instance.handle == bar) else {
            return;
        };
        let Some(screen) = self.screen_of_bar(bar) else {
            return;
        };
        let instance = &self.bars[index];
        let origin = MoveTarget {
            screen,
            edge: instance.spec.edge,
        };
        let (thickness, width) = (instance.spec.thickness_logical_pixels, instance.spec.width);
        let chip = self.move_bar_chip(index, true);
        self.screens.moving = Some(MoveBar {
            bar,
            session: MoveSession::new(origin),
            thickness,
            width,
            chip,
        });
        if self
            .host
            .handle()
            .start_interval_timer(MOVE_BAR_TIMER, PICKUP_WAIT)
            .is_err()
        {
            self.end_moving_bar();
        }
    }

    /// A left press on the bar being moved picks it up: plain Esc is taken
    /// for the drag, and the chip says when it cannot be.
    fn pick_up_bar(&mut self) {
        let escape = EscapeHotkey::register(self.host.handle()).ok();
        let held = escape.is_some();
        let Some(moving) = self.screens.moving.as_mut() else {
            return;
        };
        if !moving.session.pick_up(escape) {
            return;
        }
        self.host.handle().stop_timer(MOVE_BAR_TIMER);
        if !held && let Some(chip) = moving.chip.as_mut() {
            let line = self.language.catalog.text(copy::MOVE_BAR_LINE_NO_ESCAPE);
            chip.chip.set_line(line.to_owned());
            let handle = chip.handle;
            self.redraw_move_bar_chip(handle);
        }
    }

    /// The displays changed: a bar being moved stays where it was.
    pub(in crate::app::state) fn end_move_for_displays(&mut self) {
        self.step_moving_bar(MoveInput::DisplaysChanged);
    }

    /// The wait for a pickup ran out.
    pub(in crate::app::state) fn on_move_bar_timer(&mut self) {
        self.host.handle().stop_timer(MOVE_BAR_TIMER);
        self.step_moving_bar(MoveInput::TimedOut);
    }

    pub(in crate::app::state) fn is_moving_bar(&self) -> bool {
        self.screens.moving.is_some()
    }

    /// A pointer event on a bar while one is being moved. Returns whether it
    /// was for the bar being moved, which answers nothing else meanwhile.
    pub(in crate::app::state) fn on_move_bar_mouse(
        &mut self,
        window: WindowHandle,
        event: MouseEvent,
    ) -> bool {
        let Some(moving) = self
            .screens
            .moving
            .as_ref()
            .filter(|moving| moving.bar == window)
        else {
            return false;
        };
        let input = match event {
            MouseEvent::Pressed {
                button: MouseButton::Left,
                ..
            } => {
                self.pick_up_bar();
                return true;
            }
            MouseEvent::Pressed { .. } => MoveInput::OtherPress,
            MouseEvent::Moved { .. } if moving.session.carrying() => {
                MoveInput::Moved(self.move_target_under_pointer())
            }
            MouseEvent::Released {
                button: MouseButton::Left,
                ..
            } => MoveInput::Released,
            MouseEvent::CaptureLost => MoveInput::CaptureLost,
            _ => return true,
        };
        self.step_moving_bar(input);
        true
    }

    /// Esc, registered while a bar is being moved, was pressed.
    pub(in crate::app::state) fn on_move_bar_escape(&mut self) {
        self.step_moving_bar(MoveInput::Escape);
    }

    /// Take `input` into the move under way, and do what it asks.
    pub(super) fn step_moving_bar(&mut self, input: MoveInput) {
        let Some(moving) = self.screens.moving.as_mut() else {
            return;
        };
        let bar = moving.bar;
        match moving.session.step(input) {
            MoveOutcome::Wait => {}
            MoveOutcome::ShowGhost(target) => self.show_bar_ghost(target),
            MoveOutcome::Commit(target) => {
                self.end_moving_bar();
                self.put_bar_at(bar, target);
            }
            MoveOutcome::End => self.end_moving_bar(),
        }
    }

    /// End the move with the bar where it is: plain Esc is let go with the
    /// steps, and the ghost and the chip go.
    pub(in crate::app::state) fn end_moving_bar(&mut self) {
        let Some(mut moving) = self.screens.moving.take() else {
            return;
        };
        let chip = moving.chip.take();
        self.let_notice_go(chip);
        self.host.handle().stop_timer(MOVE_BAR_TIMER);
        if moving.session.ghost().is_some()
            && let Err(error) = self.drag_window.hide_ghost()
        {
            self.note_render_failure("bar ghost hide failed", &error);
        }
    }

    /// The connected screen `bar` is on, by its place.
    pub(super) fn screen_of_bar(&self, bar: WindowHandle) -> Option<usize> {
        let device = &self
            .bars
            .iter()
            .find(|instance| instance.handle == bar)?
            .monitor_device_name;
        self.settings
            .screens
            .iter()
            .position(|screen| screen.monitor.device_name.eq_ignore_ascii_case(device))
    }
}
