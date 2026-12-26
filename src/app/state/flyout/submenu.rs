//! The submenu's window beside the window list surface: created once and
//! never activated, so the menu keeps the foreground and the keyboard while
//! it shows. It is shown without activation, raised without it, placed by
//! `cascade_placement` and drawn after its menu; it slides out sideways from
//! the menu, and leaves first whenever the menu closes, with the menu's exit,
//! or on its own when it closes or its row scrolls out of sight. The
//! pointer's rest on the menu's rows opens and closes it after Windows' menu
//! delay.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::surface_exit::{SurfaceId, submenu_leave};
use super::super::timers::surface_timers::SUBMENU_HOVER_TIMER;
use super::super::glass::{GlassStand, arrival, panel_glass};
use super::cascade_place::{SUBMENU_GAP, cascade_placement};
use super::flyout_frame::FlyoutFrame;
use crate::error::Error;
use crate::platform::{
    MouseButton, MouseEvent, PhysicalPoint, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_flyout_window,
};
use crate::render::{
    DpiScale, LogicalPoint, MotionScale, Presence, RenderDevice, SurfaceOpacity, Timing, WindowSurface,
};
use crate::ui::motion::SUBMENU;
use crate::ui::{FlyoutPointer, FlyoutRow, HoverAt, HoverStep, WindowFlyout, hover_step};

/// The submenu's window and what the pointer last did around it. Field
/// order is drop order: the surface releases before the window goes.
pub(in crate::app::state) struct SubmenuWindow {
    pub(in crate::app::state) surface: WindowSurface,
    /// How its window stands with its glass.
    pub(in crate::app::state) glass: GlassStand,
    pub(in crate::app::state) visible: bool,
    /// The menu row the pointer last rested on, and what it rests on now.
    pub(in crate::app::state) hover: (Option<usize>, HoverAt),
    /// Where the pointer last was on the menu, in its DIPs.
    pub(in crate::app::state) pointer: Option<LogicalPoint>,
    /// The menu delay, read as the menu opened.
    pub(in crate::app::state) delay: Duration,
    /// The menu's last input was a key, so a submenu it opens marks a row.
    pub(in crate::app::state) by_keyboard: bool,
    pub(in crate::app::state) window: Window,
}

impl SubmenuWindow {
    /// Create the window, hidden, at `placement`.
    pub(in crate::app::state) fn new(
        render_device: &RenderDevice,
        placement: ScreenRectangle,
        dpi: u32,
    ) -> Result<SubmenuWindow, Error> {
        let window = create_flyout_window(placement)?;
        // Never undone: the submenu never takes the foreground.
        window.handle().set_activatable(false);
        let size = PhysicalSize { width: 64, height: 64 };
        let mut surface = render_device.create_window_surface(window.handle(), size, dpi, SurfaceOpacity::Translucent)?;
        surface.set_presence(Presence::Rest(1.0), MotionScale::Off)?;
        Ok(SubmenuWindow {
            surface,
            glass: GlassStand::default(),
            visible: false,
            hover: (None, HoverAt::Outside),
            pointer: None,
            delay: Duration::ZERO,
            by_keyboard: false,
            window,
        })
    }

    pub(in crate::app::state) fn handle(&self) -> WindowHandle {
        self.window.handle()
    }
}

impl AppState {
    /// Place and draw the open menu's submenu beside it; hide the window when
    /// there is none, and close the submenu once its row is out of sight.
    pub(in crate::app::state) fn place_and_draw_submenu(&mut self) {
        // Open again while it leaves: it turns back from where it is.
        let open = self.flyout.flyout.as_ref().is_some_and(|flyout| flyout.child().is_some());
        if open && self.exits.is_leaving(SurfaceId::Submenu) {
            self.cancel_exit(SurfaceId::Submenu, false);
        }
        let bar = self.flyout.opened_for.and_then(|(on, _)| self.bars.iter().find(|bar| bar.handle == on));
        let opener = self.flyout.flyout.as_ref().and_then(|flyout| {
            let action = match flyout.rows().get(flyout.opener()?) {
                Some(FlyoutRow::Action { action, .. }) => *action,
                _ => return None,
            };
            Some(flyout.row_rect(action))
        });
        let (Some(bar), Some(opener)) = (bar, opener) else {
            self.leave_submenu();
            return;
        };
        let Some(opener) = opener else {
            if let Some(flyout) = self.flyout.flyout.as_mut() {
                flyout.close_child();
            }
            self.leave_submenu();
            return;
        };
        let (dpi, edge) = (bar.dpi, bar.spec.edge);
        let work_area = bar.stand_among(&self.bars).work_area;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let left = bar.handle.screen_bounds().left;
        let notch = bar.bar.notch_span().map(|span| span.map(|x| left + scale.logical_to_physical(x)).into());
        let measure = self.render_device.text_core().measure_context();
        let Some(child) = self.flyout.flyout.as_mut().and_then(WindowFlyout::child_mut) else {
            return;
        };
        child.fit_text(&|text, style| measure.measure_text(text, style).width);
        let size = child.size();
        let px = |logical: f32| scale.logical_to_physical(logical);
        let margin = px(WindowFlyout::shadow_margin());
        let parent = self.flyout.handle.screen_bounds();
        let panel = ScreenRectangle {
            left: parent.left + margin,
            top: parent.top + margin,
            right: parent.right - margin,
            bottom: parent.bottom - margin,
        };
        let first_row = px(child.first_row_top().unwrap_or_default());
        let spacing = (margin, px(SUBMENU_GAP), first_row);
        let (width, height) = (px(size.width), px(size.height));
        let placement = cascade_placement((edge, notch), (panel, parent.top + px(opener.top)), work_area, (width, height), spacing);
        let stood = !self.glass.studio.has_failed();
        let Some(child) = self.flyout.flyout.as_mut().and_then(WindowFlyout::child_mut) else {
            return;
        };
        let frame = FlyoutFrame::new((&self.render_device, self.motion_scale), &self.settings, &self.glass);
        let submenu = &mut self.flyout.submenu;
        if !submenu.visible {
            // It slides out sideways from the menu, away from it.
            let outward = if placement.left + placement.right >= panel.left + panel.right { -1.0 } else { 1.0 };
            let offset = LogicalPoint { x: outward * SUBMENU.enter_distance(), y: 0.0 };
            let presence = Presence::ShowFrom { offset, timing: SUBMENU.enter };
            let (presence, motion) = arrival(presence, self.motion_scale, panel_glass(&self.settings, &self.glass).is_some());
            let _ = submenu.surface.set_presence(presence, motion);
        }
        submenu.window.handle().move_to(placement);
        let physical = PhysicalSize { width: width.max(1) as u32, height: height.max(1) as u32 };
        let drawn = frame.draw(child, (&mut submenu.surface, &mut submenu.glass), (physical, dpi));
        self.after_panel_frame(stood);
        if let Err(error) = drawn {
            self.note_render_failure("submenu draw failed", &error);
            return;
        }
        if !self.flyout.submenu.visible {
            self.flyout.submenu.window.show();
            self.flyout.submenu.handle().watch_first_hit_test();
            self.flyout.submenu.visible = true;
        }
    }

    /// Hide the submenu's window at once and forget the pointer's rest.
    pub(in crate::app::state) fn hide_submenu(&mut self) {
        self.end_submenu(false, SUBMENU.exit);
    }

    /// The menu is closing: the submenu leaves with its exit, fading over
    /// the menu's `timing`, or hides at once; the pointer's rest is forgotten.
    /// One already leaving on its own ends with the menu all the same, never
    /// after it.
    pub(in crate::app::state) fn end_submenu(&mut self, with_exit: bool, timing: Timing) {
        self.host.handle().stop_timer(SUBMENU_HOVER_TIMER);
        self.flyout.submenu.hover = (None, HoverAt::Outside);
        self.flyout.submenu.pointer = None;
        let shown = std::mem::take(&mut self.flyout.submenu.visible);
        if !shown && !self.exits.is_leaving(SurfaceId::Submenu) {
            return;
        }
        let left = with_exit && self.begin_exit(SurfaceId::Submenu, submenu_leave(Some(timing)), (false, None));
        if !left {
            self.finish_exit(SurfaceId::Submenu);
        }
    }

    /// No submenu is open: its window leaves on its own, as a menu does.
    fn leave_submenu(&mut self) {
        if !std::mem::take(&mut self.flyout.submenu.visible) {
            return;
        }
        let motion = self.exit_motion();
        let leaves = motion != MotionScale::Off;
        if !(leaves && self.begin_exit(SurfaceId::Submenu, submenu_leave(None), (false, None))) {
            self.hide_left(SurfaceId::Submenu);
        }
    }

    /// A pointer event reached the submenu's window.
    pub(in crate::app::state) fn on_submenu_mouse_input(&mut self, event: MouseEvent) {
        if !self.flyout.submenu.visible {
            return;
        }
        let scale = DpiScale::from_dots_per_inch(self.flyout.submenu.handle().dpi());
        let local = |position: PhysicalPoint| LogicalPoint {
            x: scale.physical_to_logical(position.x),
            y: scale.physical_to_logical(position.y),
        };
        let (pointer, shift) = match event {
            MouseEvent::Moved { position } => (FlyoutPointer::Moved(local(position)), None),
            MouseEvent::Exited | MouseEvent::CaptureLost => (FlyoutPointer::Exited, None),
            MouseEvent::Pressed { button: MouseButton::Left, position, modifiers, .. } => {
                (FlyoutPointer::Pressed(local(position)), Some(modifiers.shift))
            }
            MouseEvent::Released { button: MouseButton::Left, position, modifiers } => {
                (FlyoutPointer::Released(local(position)), Some(modifiers.shift))
            }
            MouseEvent::Released { button: MouseButton::Right, position, .. } => {
                self.open_jump_cascade(Some(local(position)), true);
                return;
            }
            _ => return,
        };
        if let FlyoutPointer::Moved(_) = pointer {
            self.flyout.submenu.hover.1 = HoverAt::Child;
        }
        self.flyout.submenu.by_keyboard = false;
        let Some(flyout) = self.flyout.flyout.as_mut() else {
            return;
        };
        if let Some(shift) = shift {
            flyout.set_shift(shift);
        }
        let outcome = flyout.on_child_pointer(pointer);
        self.act_on_flyout_outcome(outcome);
    }

    /// The pointer moved on the menu to `point`, or off it: a rest on a new
    /// row starts the menu delay again.
    pub(in crate::app::state) fn note_menu_hover(&mut self, point: Option<LogicalPoint>) {
        let Some(flyout) = self.flyout.flyout.as_ref().filter(|_| self.menu_has_submenus()) else {
            return;
        };
        let (row, at) = match point {
            Some(point) => (flyout.hovered_row(point), flyout.hover_at(point)),
            None => (None, HoverAt::Outside),
        };
        let submenu = &mut self.flyout.submenu;
        submenu.pointer = point;
        let restarts = hover_restarts(submenu.hover.0, row);
        submenu.hover = (row, at);
        if restarts {
            let delay = submenu.delay;
            let _ = self.host.handle().start_interval_timer(SUBMENU_HOVER_TIMER, delay);
        }
    }

    /// The pointer rested for the menu delay: the submenu opens, closes or
    /// stays as `hover_step` says.
    pub(in crate::app::state) fn on_submenu_hover_timer(&mut self) {
        self.host.handle().stop_timer(SUBMENU_HOVER_TIMER);
        let open = self.flyout.flyout.as_ref().map(|flyout| flyout.child().is_some());
        let (_, at) = self.flyout.submenu.hover;
        let pointer = self.flyout.submenu.pointer;
        match rest_step(self.menu_has_submenus(), open.unwrap_or_default(), at) {
            HoverStep::Open => self.open_rested_submenu(),
            HoverStep::Close => {
                if let Some(flyout) = self.flyout.flyout.as_mut() {
                    flyout.close_child();
                    // The mark follows the pointer again.
                    if let Some(point) = pointer {
                        flyout.on_pointer(FlyoutPointer::Moved(point));
                    }
                }
                self.place_and_draw_flyout();
            }
            HoverStep::Keep => {}
        }
    }
}

/// Whether the pointer, last on the menu row `previous`, now on `now`, moved
/// onto a row anew: only then does the menu delay start again, so a rest
/// keeps counting while the pointer moves within one row or off the menu.
fn hover_restarts(previous: Option<usize>, now: Option<usize>) -> bool {
    now.is_some() && now != previous
}

/// What a rest of the pointer does once the menu delay ran out: nothing once
/// the Quick Link menu is gone (`menu_open` false), else as `hover_step` says
/// for a submenu `child_open` or not.
fn rest_step(menu_open: bool, child_open: bool, at: HoverAt) -> HoverStep {
    match menu_open {
        true => hover_step(child_open, at),
        false => HoverStep::Keep,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{hover_restarts, rest_step};
    use crate::ui::{HoverAt, HoverStep};

    #[test]
    fn the_menu_delay_starts_again_only_on_a_new_row() {
        assert!(hover_restarts(None, Some(3)), "onto a row from off the menu");
        assert!(hover_restarts(Some(2), Some(3)), "onto the next row");
        assert!(!hover_restarts(Some(3), Some(3)), "within the same row");
        assert!(!hover_restarts(Some(3), None), "off the menu, the rest keeps counting");
    }

    #[test]
    fn a_rest_that_ends_after_the_menu_closed_does_nothing() {
        for (child_open, at) in [(false, HoverAt::Opener), (true, HoverAt::OtherRow)] {
            assert_eq!(rest_step(false, child_open, at), HoverStep::Keep, "{child_open} {at:?}");
        }
        assert_eq!(rest_step(true, false, HoverAt::Opener), HoverStep::Open);
        assert_eq!(rest_step(true, true, HoverAt::OtherRow), HoverStep::Close);
    }
}
