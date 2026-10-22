//! The window list surface's window: created once, hidden, and opened over a
//! bar's button by the click that asks for it, taking the foreground then so
//! its keys arrive here, or by a hover as a preview that never takes it. It
//! closes on Esc, on a click away (the focus stays where that click put it),
//! and on any bar; closing without choosing a window gives the focus back to
//! the window that was active when it opened, first, so Windows never
//! activates whatever is next in between. Field order is drop order: the live
//! thumbnails unregister, then the surface releases, then the window goes.

// -- Crate Imports --
use super::AppState;
use super::chip_place::{chip_placement, clear_of_chip};
use super::close_routing::{FlyoutCloseStep, flyout_close_steps};
use super::previews::PreviewState;
use super::timers::{FLYOUT_DEADLINE_TIMER, FLYOUT_MOTION_TIMER};
use crate::app::windows::menu_capture::MenuCapture;
use crate::error::Error;
use crate::platform::{
    ForeignWindow, Monitor, PhysicalSize, ScreenRectangle, ThumbnailLink, Window, WindowHandle,
    create_flyout_window, return_focus,
};
use crate::render::{
    Color, DpiScale, LogicalRect, MotionScale, Presence, RenderDevice, SurfaceOpacity,
    WindowSurface,
};
use crate::ui::{FlyoutKind, WindowButtonHit, WindowFlyout};

/// The surface's window and what it shows.
pub(super) struct FlyoutInstance {
    pub(super) handle: WindowHandle,
    /// Live previews of the windows its cards show, by window id.
    pub(super) thumbnails: Vec<(u64, ThumbnailLink)>,
    pub(super) surface: WindowSurface,
    pub(super) flyout: Option<WindowFlyout>,
    /// The bar and the button it was opened from.
    pub(super) opened_for: Option<(WindowHandle, WindowButtonHit)>,
    /// The window active when it opened: the focus goes back to it.
    pub(super) return_to: Option<ForeignWindow>,
    /// The windows a menu showed when it opened: its close rows act on these alone.
    pub(super) captured: MenuCapture,
    /// The windows its rows show, each with the generation it had then: a
    /// card acts only on the window it showed.
    pub(super) shown: Vec<(ForeignWindow, u32)>,
    /// Wheel movement short of a notch, kept for the next turn.
    pub(super) wheel_rest: i32,
    pub(super) visible: bool,
    /// The hover's hold on a preview, and its motion.
    pub(super) preview: PreviewState,
    /// Where the bar's menu opens, in the bar's DIPs, while it is open.
    pub(super) anchor: Option<LogicalRect>,
    pub(super) window: Window,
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
        window.handle().set_activatable(false);
        Ok(FlyoutInstance {
            handle: window.handle(),
            thumbnails: Vec::new(),
            surface,
            flyout: None,
            opened_for: None,
            return_to: None,
            captured: MenuCapture::default(),
            shown: Vec::new(),
            wheel_rest: 0,
            visible: false,
            preview: PreviewState::default(),
            anchor: None,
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
        self.end_preview_motion();
        self.close_status_flyout(false);
        self.drop_hover_card();
        if !matches!(flyout.kind(), FlyoutKind::BarMenu | FlyoutKind::Capture) {
            self.flyout.anchor = None;
        }
        self.flyout.flyout = Some(flyout);
        self.flyout.opened_for = Some((bar, hit));
        self.flyout.return_to = return_to;
        self.flyout.preview.refused.clear();
        let _ = self.flyout.surface.set_presence(Presence::Rest(1.0), MotionScale::Off);
        self.place_and_draw_flyout();
        if !self.flyout.visible {
            return;
        }
        self.flyout.handle.set_activatable(true);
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
        if let Some(flyout) = self.flyout.flyout.as_mut() {
            let measure = self.render_device.text_core().measure_context();
            flyout.fit_text(&|text, style| measure.measure_text(text, style).width);
            flyout.fit_name(&|text, style| measure.caret_stops(text, style));
        }
        let bar = self.bars.iter().find(|bar| bar.handle == bar_window);
        let (Some(bar), Some(_)) = (bar, &self.flyout.flyout) else {
            self.close_flyout(false);
            return;
        };
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let work_area = bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let anchor = self.flyout.anchor.or_else(|| bar.bar.window_button_rect(hit));
        let button = anchor.unwrap_or_default();
        // Captured first: a card showing a minimized window grows the panel.
        self.capture_flyout_windows(dpi);
        let Some(flyout) = &self.flyout.flyout else {
            return;
        };
        let size = flyout.size();
        let (width, height) = (scale.logical_to_physical(size.width), scale.logical_to_physical(size.height));
        let center = (
            bar_bounds.left + scale.logical_to_physical((button.left + button.right) / 2.0),
            bar_bounds.top + scale.logical_to_physical((button.top + button.bottom) / 2.0),
        );
        let placement = clear_of_chip(
            edge,
            chip_placement(edge, bar_bounds, center, work_area, (width, height)),
            self.runs.chip.bounds(),
            work_area,
        );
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
        let drawn = instance.surface.resize(physical, dpi).and_then(|()| {
            let Some(flyout) = &instance.flyout else {
                return Ok(());
            };
            let mut painter = flyout.painter(&palette);
            let (device, motion) = (&self.render_device, self.motion_scale);
            let surface = &mut instance.surface;
            surface.draw_with_layers(device, Color::TRANSPARENT, motion, &mut painter)
        });
        match drawn {
            Ok(()) => instance.visible = true,
            Err(error) => self.note_render_failure("window list surface draw failed", &error),
        }
        self.sync_thumbnails();
    }

    /// Close the surface. When nothing was chosen, the focus goes back first
    /// to the window that was active when it opened.
    pub(super) fn close_flyout(&mut self, give_focus_back: bool) {
        if !self.flyout.visible {
            return;
        }
        self.flyout.visible = false;
        self.drop_hover_card();
        self.flyout.thumbnails.clear();
        self.end_preview_motion();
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
        self.flyout.anchor = None;
        self.flyout.captured = MenuCapture::default();
        self.flyout.shown.clear();
        self.flyout.wheel_rest = 0;
        self.host.handle().stop_timer(FLYOUT_DEADLINE_TIMER);
        self.host.handle().stop_timer(FLYOUT_MOTION_TIMER);
        self.flyout.handle.set_activatable(false);
        self.clear_member_underline();
        self.refresh_window_lists();
    }

    /// Whether the surface is open and holding the focus for `hit` on `bar`;
    /// a preview is not.
    pub(super) fn flyout_open_for(&self, bar: WindowHandle, hit: WindowButtonHit) -> bool {
        self.flyout.visible
            && self.flyout.opened_for == Some((bar, hit))
            && self
                .flyout
                .flyout
                .as_ref()
                .is_some_and(WindowFlyout::is_held)
    }
}
