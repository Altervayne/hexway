//! The status window: one window apart from the window list's, created once
//! and hidden, showing one status panel at a time, opened by a left click on
//! its element and taking the foreground then so its keys arrive here. Only
//! one of Start, the window list surface and a status panel is open at once.
//! It closes on Esc and Alt+F4, on a click away, on a press on any bar, when
//! Start opens, and when its bar goes; closing gives the focus back to the
//! window active when it opened, first, so Windows never activates whatever
//! is next in between. Field order is drop order: the surface releases, then
//! the window goes.

// Submodules.
mod calendar_panel;
mod placement;
mod status_input;
mod status_press;

// -- Crate Imports --
use super::AppState;
use crate::app::status::PanelToggle;
use crate::error::Error;
use crate::platform::{
    ForeignWindow, Monitor, PhysicalSize, ScreenRectangle, Window, WindowHandle,
    create_status_window, return_focus,
};
use crate::render::{MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::ui::{CalendarPanel, StartAnchor};

/// What a status element opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum StatusKind {
    /// The clock's calendar.
    Calendar,
}

/// The status window and what it shows.
pub(super) struct StatusFlyoutInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) panel: Option<CalendarPanel>,
    /// The bar and the element it was opened from, and where on the bar.
    pub(super) opened_for: Option<(WindowHandle, StatusKind)>,
    pub(super) anchor: Option<StartAnchor>,
    /// The window active when it opened: the focus goes back to it.
    pub(super) return_to: Option<ForeignWindow>,
    /// What was in front at the last press on a status element.
    pub(super) press_return: Option<ForeignWindow>,
    /// Wheel movement short of a notch, kept for the next turn.
    pub(super) wheel_rest: i32,
    pub(super) visible: bool,
    pub(super) toggle: PanelToggle<WindowHandle, StatusKind>,
    pub(super) window: Window,
}

impl StatusFlyoutInstance {
    pub(super) fn new(
        render_device: &RenderDevice,
        monitors: &[Monitor],
    ) -> Result<StatusFlyoutInstance, Error> {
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
        let window = create_status_window(placement)?;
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
        window.handle().set_activatable(false);
        Ok(StatusFlyoutInstance {
            handle: window.handle(),
            surface,
            panel: None,
            opened_for: None,
            anchor: None,
            return_to: None,
            press_return: None,
            wheel_rest: 0,
            visible: false,
            toggle: PanelToggle::default(),
            window,
        })
    }
}

impl AppState {
    /// Close the status window. The focus goes back first to the window that
    /// was active when it opened, unless the focus already went elsewhere.
    pub(super) fn close_status_flyout(&mut self, give_focus_back: bool) {
        if !self.status_flyout.visible {
            return;
        }
        let instance = &mut self.status_flyout;
        instance.visible = false;
        instance.toggle.closed();
        if give_focus_back {
            instance.return_to.into_iter().for_each(return_focus);
        }
        instance.window.hide();
        let _ = instance.surface.set_presence(Presence::Hidden, MotionScale::Off);
        let _ = instance.surface.release_layers();
        let _ = instance.surface.commit();
        instance.panel = None;
        instance.anchor = None;
        instance.wheel_rest = 0;
        instance.handle.set_activatable(false);
        if let Some((bar, _)) = instance.opened_for.take() {
            self.mark_calendar_open_on(bar, false);
        }
        self.want_browse(None);
        self.release_pop_holds();
        self.refresh_window_lists();
    }

    /// Show on a bar's clock whether its calendar is open.
    pub(super) fn mark_calendar_open_on(&mut self, bar_window: WindowHandle, open: bool) {
        if let Some(bar_instance) = self.bar_for(bar_window) {
            if bar_instance.bar.set_calendar_open(open) {
                bar_instance.handle.invalidate_all();
            }
        }
    }

    /// Whether the status window is open on `bar`.
    pub(super) fn status_open_on(&self, bar: WindowHandle) -> bool {
        self.status_flyout.visible
            && self.status_flyout.opened_for.is_some_and(|(open_bar, _)| open_bar == bar)
    }
}
