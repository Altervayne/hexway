//! Start's backing: the create-once popup window and its surface, the
//! click-through window beneath it that carries its shadow, and Start's ui
//! state. Shown and hidden, never rebuilt.

// -- Crate Imports --
use super::start_frame::main_rows;
use crate::config::BarStyle;
use crate::error::Error;
use crate::locale::Catalog;
use crate::platform::{
    ForeignWindow, Monitor, PathPresence, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_popup_window,
    create_shadow_window,
};
use crate::config::LayoutNotice;
use crate::render::theme::Palette;
use crate::render::{
    Color, DpiScale, LogicalRect, MotionScale, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::{START_SIZE, Start, StartPainter, draw_start_shadow};

// ##################
// # Start instance #
// ##################

/// Start and everything that backs it. Field order is drop order: each surface
/// releases before its window is destroyed.
pub(super) struct StartInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) shadow_handle: WindowHandle,
    pub(super) shadow_surface: WindowSurface,
    pub(super) start: Start,
    /// Whether Start is on screen, closing or not.
    pub(super) visible: bool,
    /// Whether the close fade runs; Start hides when it ends.
    pub(super) closing: bool,
    /// The bar whose Start button opened it, and when its entry began.
    pub(super) opened_from: Option<WindowHandle>,
    pub(super) opened_at: Option<std::time::Instant>,
    /// What was in front before Start opened: a status panel opened from a
    /// bar while Start shows gives the focus back there.
    pub(super) return_to: Option<ForeignWindow>,
    /// Whether the app in front when Start opened ran in exclusive fullscreen.
    pub(super) over_exclusive: bool,
    pub(super) dpi: u32,
    /// Where the panel sits inside the shadow window, in its DIPs.
    pub(super) shadow_panel: LogicalRect,
    pub(super) shadow_window: Window,
    pub(super) window: Window,
    /// What reading the layout last moved, as Settings last said it.
    pub(super) layout_notice: LayoutNotice,
    /// The rows the main screen gives Start, read again on a display or
    /// settings change (`refresh_start_rows`).
    pub(super) main_rows: u32,
    /// What the probes last found of each path Start opens.
    pub(super) probed: Vec<(String, PathPresence)>,
}

impl StartInstance {
    /// Build Start once, hidden, sized for the primary monitor; each open
    /// places and sizes it again.
    pub(super) fn new(
        render_device: &RenderDevice,
        monitors: &[Monitor],
        catalog: &'static Catalog,
    ) -> Result<StartInstance, Error> {
        let seed_monitor = monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .unwrap_or(&monitors[0]);
        let dpi = seed_monitor.dpi;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let physical_size = PhysicalSize {
            width: scale.logical_to_physical(START_SIZE.width) as u32,
            height: scale.logical_to_physical(START_SIZE.height) as u32,
        };
        let placement = ScreenRectangle {
            left: seed_monitor.work_area.left,
            top: seed_monitor.work_area.top,
            right: seed_monitor.work_area.left + physical_size.width as i32,
            bottom: seed_monitor.work_area.top + physical_size.height as i32,
        };
        let window = create_popup_window(placement)?;
        let shadow_window = create_shadow_window(placement)?;
        let mut surface = render_device.create_window_surface(
            window.handle(),
            physical_size,
            dpi,
            SurfaceOpacity::Translucent,
        )?;
        let mut shadow_surface = render_device.create_window_surface(
            shadow_window.handle(),
            physical_size,
            dpi,
            SurfaceOpacity::Translucent,
        )?;
        // Hidden windows show nothing when shown again until a frame commits.
        surface.set_presence(crate::render::Presence::Hidden, MotionScale::Off)?;
        shadow_surface.set_presence(crate::render::Presence::Hidden, MotionScale::Off)?;
        surface.commit()?;
        Ok(StartInstance {
            handle: window.handle(),
            surface,
            shadow_handle: shadow_window.handle(),
            shadow_surface,
            start: Start::new(catalog),
            visible: false,
            closing: false,
            opened_from: None,
            opened_at: None,
            return_to: None,
            over_exclusive: false,
            dpi,
            shadow_panel: LogicalRect {
                left: 0.0,
                top: 0.0,
                right: START_SIZE.width,
                bottom: START_SIZE.height,
            },
            shadow_window,
            window,
            layout_notice: LayoutNotice::default(),
            main_rows: main_rows(seed_monitor.work_area, dpi),
            probed: Vec::new(),
        })
    }

    /// Draw Start and its layers.
    pub(super) fn draw(
        &mut self,
        render_device: &RenderDevice,
        palette: &Palette,
        motion_scale: MotionScale,
    ) -> Result<(), Error> {
        let mut painter = StartPainter {
            start: &mut self.start,
            palette,
        };
        self.surface.draw_with_layers(
            render_device,
            palette.surface_base,
            motion_scale,
            &mut painter,
        )?;
        Ok(())
    }

    /// Move both surfaces onto `render_device` at Start's own scale: a rebound
    /// surface takes its window's DPI, which is the screen's.
    pub(super) fn rebind(&mut self, render_device: &RenderDevice) -> Result<(), Error> {
        self.surface.rebind(render_device)?;
        self.shadow_surface.rebind(render_device)?;
        self.surface.resize(self.handle.client_size(), self.dpi)?;
        self.shadow_surface.resize(self.shadow_handle.client_size(), self.dpi)?;
        Ok(())
    }

    /// Draw the shadow beneath Start's panel, bitten where the notch bites
    /// the panel.
    pub(super) fn draw_shadow(
        &mut self,
        render_device: &RenderDevice,
        palette: &Palette,
        style: BarStyle,
    ) -> Result<(), Error> {
        let panel = self.shadow_panel;
        let bite = self.start.notch_bite().map(|bite| LogicalRect {
            left: panel.left + bite.left,
            top: panel.top + bite.top,
            right: panel.left + bite.right,
            bottom: panel.top + bite.bottom,
        });
        self.shadow_surface
            .draw(render_device, Color::TRANSPARENT, |context| {
                draw_start_shadow(context, palette, style, panel, bite)
            })?;
        Ok(())
    }
}
