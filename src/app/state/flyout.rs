//! The window list surface's window: created once, hidden, and opened over a
//! bar's button by the click that asks for it, taking the foreground then so
//! its keys arrive here. It closes on Esc, on a click away (the focus stays
//! where that click put it), and on any bar; closing without choosing a window
//! gives the focus back to the window that was active when it opened, first,
//! so Windows never activates whatever is next in between. Field order is drop
//! order: the surface releases before its window is destroyed.

// -- Crate Imports --
use super::AppState;
use super::chip_place::chip_placement;
use super::close_routing::{FlyoutCloseStep, flyout_close_steps};
use super::timers::FLYOUT_DEADLINE_TIMER;
use crate::app::windows::menu_capture::MenuCapture;
use crate::error::Error;
use crate::platform::{
    ForeignWindow, Monitor, PhysicalSize, ScreenRectangle, Window, WindowHandle,
    create_flyout_window, return_focus,
};
use crate::render::{
    Color, DpiScale, LogicalRect, MotionScale, Presence, RenderDevice, SurfaceOpacity,
    WindowSurface,
};
use crate::ui::{FlyoutOutcome, WindowButtonHit, WindowFlyout};

/// The surface's window and what it shows.
pub(super) struct FlyoutInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) flyout: Option<WindowFlyout>,
    /// The bar and the button it was opened from.
    pub(super) opened_for: Option<(WindowHandle, WindowButtonHit)>,
    /// The window active when it opened: the focus goes back to it.
    pub(super) return_to: Option<ForeignWindow>,
    /// The windows a menu showed when it opened: its close rows act on these
    /// alone, so a window that opened since is never closed from it.
    pub(super) captured: MenuCapture,
    /// Wheel movement short of a notch, kept for the next turn.
    pub(super) wheel_rest: i32,
    pub(super) visible: bool,
    window: Window,
}

impl FlyoutInstance {
    pub(super) fn new(
        render_device: &RenderDevice,
        monitors: &[Monitor],
    ) -> Result<FlyoutInstance, Error> {
        let monitor = monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .unwrap_or(&monitors[0]);
        let placement = ScreenRectangle {
            left: monitor.work_area.left,
            top: monitor.work_area.top,
            right: monitor.work_area.left + 64,
            bottom: monitor.work_area.top + 64,
        };
        let window = create_flyout_window(placement)?;
        let mut surface = render_device.create_window_surface(
            window.handle(),
            PhysicalSize {
                width: 64,
                height: 64,
            },
            monitor.dpi,
            SurfaceOpacity::Translucent,
        )?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        Ok(FlyoutInstance {
            handle: window.handle(),
            surface,
            flyout: None,
            opened_for: None,
            return_to: None,
            captured: MenuCapture::default(),
            wheel_rest: 0,
            visible: false,
            window,
        })
    }
}

impl AppState {
    /// Open `flyout` over `hit` on the bar `bar`, the focus to go back to
    /// `return_to` when it closes without choosing a window.
    pub(super) fn open_flyout(
        &mut self,
        bar: WindowHandle,
        hit: WindowButtonHit,
        flyout: WindowFlyout,
        return_to: Option<ForeignWindow>,
    ) {
        self.flyout.flyout = Some(flyout);
        self.flyout.opened_for = Some((bar, hit));
        self.flyout.return_to = return_to;
        self.place_and_draw_flyout();
        if !self.flyout.visible {
            return;
        }
        self.flyout.window.show_activated();
        self.flyout.handle.take_keyboard_focus();
        // A top-most surface that does not have the focus would swallow
        // clicks and never see Esc: it stays closed instead.
        if !self.flyout.handle.is_foreground() {
            self.close_flyout(false);
            eprintln!("hexway: the window list could not take the focus, so it stays closed");
            return;
        }
        // No button shows as active while the surface is in front.
        self.refresh_window_lists();
    }

    /// Place the surface beside its button and draw it; hide it when the bar
    /// or the button is gone.
    pub(super) fn place_and_draw_flyout(&mut self) {
        let Some((bar_window, hit)) = self.flyout.opened_for else {
            return;
        };
        let bar = self.bars.iter().find(|bar| bar.handle == bar_window);
        let (Some(bar), Some(flyout)) = (bar, &self.flyout.flyout) else {
            self.close_flyout(false);
            return;
        };
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let work_area = bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let button = bar.bar.window_button_rect(hit).unwrap_or(LogicalRect {
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        });
        let size = flyout.size();
        let (width, height) = (
            scale.logical_to_physical(size.width),
            scale.logical_to_physical(size.height),
        );
        let center = (
            bar_bounds.left + scale.logical_to_physical((button.left + button.right) / 2.0),
            bar_bounds.top + scale.logical_to_physical((button.top + button.bottom) / 2.0),
        );
        let placement = chip_placement(edge, bar_bounds, center, work_area, (width, height));
        let wanted = flyout.wanted_icons(scale);
        for request in &wanted {
            if !self.windows.bar_icon_keys.contains(&request.key) {
                self.windows.bar_icon_keys.push(request.key);
            }
        }
        self.request_icons(wanted);
        let palette = self.settings.palette;
        let instance = &mut self.flyout;
        instance.handle.move_to(placement);
        let physical = PhysicalSize {
            width: width.max(1) as u32,
            height: height.max(1) as u32,
        };
        let drawn = instance
            .surface
            .resize(physical, dpi)
            .and_then(|()| {
                instance
                    .surface
                    .set_presence(Presence::Rest(1.0), MotionScale::Off)
            })
            .and_then(|()| {
                let Some(flyout) = &instance.flyout else {
                    return Ok(());
                };
                instance
                    .surface
                    .draw(&self.render_device, Color::TRANSPARENT, |context| {
                        flyout.draw(context, &palette)
                    })
            });
        match drawn {
            Ok(()) => instance.visible = true,
            Err(error) => self.note_render_failure("window list surface draw failed", &error),
        }
    }

    /// Close the surface. When nothing was chosen, the focus goes back first
    /// to the window that was active when it opened.
    pub(super) fn close_flyout(&mut self, give_focus_back: bool) {
        if !self.flyout.visible {
            return;
        }
        self.flyout.visible = false;
        for step in flyout_close_steps(give_focus_back) {
            match step {
                FlyoutCloseStep::ReturnFocus => {
                    self.flyout.return_to.into_iter().for_each(return_focus)
                }
                FlyoutCloseStep::Hide => self.flyout.window.hide(),
            }
        }
        self.flyout.flyout = None;
        self.flyout.opened_for = None;
        self.flyout.captured = MenuCapture::default();
        self.flyout.wheel_rest = 0;
        self.host.handle().stop_timer(FLYOUT_DEADLINE_TIMER);
        self.refresh_window_lists();
    }

    /// Whether the surface is open for `hit` on `bar`.
    pub(super) fn flyout_open_for(&self, bar: WindowHandle, hit: WindowButtonHit) -> bool {
        self.flyout.visible && self.flyout.opened_for == Some((bar, hit))
    }

    /// The surface lost activation to something else: it closes and the
    /// focus stays where that click put it.
    pub(super) fn on_flyout_deactivated(&mut self) {
        if self.flyout.visible && !self.flyout.handle.is_foreground() {
            self.close_flyout(false);
        }
    }

    /// Act on what the surface did with an input: repaint, wake for a
    /// confirm, close, or run a choice.
    pub(super) fn act_on_flyout_outcome(&mut self, outcome: FlyoutOutcome) {
        if let Some(deadline) = outcome.deadline {
            let wait = deadline.saturating_duration_since(std::time::Instant::now());
            let _ = self
                .host
                .handle()
                .start_interval_timer(FLYOUT_DEADLINE_TIMER, wait);
        }
        if outcome.dismiss {
            self.close_flyout(true);
            return;
        }
        if let Some(choice) = outcome.choice {
            self.on_flyout_choice(choice);
            return;
        }
        if outcome.redraw {
            self.place_and_draw_flyout();
        }
    }

    /// A confirm armed: show it.
    pub(super) fn on_flyout_deadline(&mut self) {
        self.host.handle().stop_timer(FLYOUT_DEADLINE_TIMER);
        if self.flyout.visible {
            self.place_and_draw_flyout();
        }
    }
}
