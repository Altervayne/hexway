//! The settings window, or the editor window, while it is open: its window
//! and surface on the shared device, its ui state, and the scale it draws
//! at. Created on open where it will live, at that screen's scale, and
//! dropped on close; field order is drop order, so the surface releases
//! before the window is destroyed.

// -- Crate Imports --
use crate::app::own_window_icon::OwnWindowIcon;
use crate::config::BarStyle;
use crate::error::Error;
use crate::locale::Catalog;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, WindowHandle, create_fixed_window, create_settings_window};
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, LogicalSize, MotionScale, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::copy::HEXWAY_SETTINGS;
use crate::ui::settings_copy::HISTORY_TITLE;
use crate::ui::{
    DetailsFace, HISTORY_SIZE, MINIMUM_HEIGHT, RECORD_MINIMUM_SIZE, RecordRequest, SETTINGS_MINIMUM_SIZE, SettingsModel, SettingsPainter,
    SettingsView,
};
use crate::ui::copy::MODULES_HISTORY_TITLE;
use crate::ui::{CONVERTER_MINIMUM_SIZE, CONVERTER_TITLE, ConverterMemory, MODULES_HISTORY_MINIMUM_SIZE, Prefill};

/// The settings window and what backs it.
pub(super) struct SettingsInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) view: SettingsView,
    pub(super) dpi: u32,
    /// The client size, in DIPs, the window opened at.
    pub(super) opened: LogicalSize,
    pub(super) _window: Window,
    /// After the window: an icon outlives the window showing it.
    icon: OwnWindowIcon,
}

impl SettingsInstance {
    /// Create the window, hidden, its client at `client` on a screen of
    /// `dpi`, and its surface at the client's size as the window reports it:
    /// the settings window, or the editor window holding what `record`
    /// names, `true` with it on the first editor opened.
    pub(super) fn new(
        render_device: &RenderDevice,
        (client, dpi): (ScreenRectangle, u32),
        (model, style): (SettingsModel, BarStyle),
        catalog: &'static Catalog,
        record: Option<(RecordRequest, bool)>,
    ) -> Result<SettingsInstance, Error> {
        let view = match record {
            Some(opens) => SettingsView::record_window(model, style, catalog, opens),
            None => SettingsView::new(model, style, catalog),
        };
        let (title, minimum) = match view.record_open() {
            Some(_) => (view.window_title(), RECORD_MINIMUM_SIZE),
            None => (catalog.text(HEXWAY_SETTINGS).to_owned(), SETTINGS_MINIMUM_SIZE),
        };
        let window = create_settings_window(client, dpi, &title)?;
        window.handle().set_minimum_size(minimum.width as u32, minimum.height as u32);
        SettingsInstance::with_window(render_device, client, window, view)
    }

    /// The colour history window: the settings window's frame at a size it
    /// keeps, which neither sizes nor maximizes.
    pub(super) fn colour_history(
        render_device: &RenderDevice,
        (client, dpi): (ScreenRectangle, u32),
        (model, style): (SettingsModel, BarStyle),
        catalog: &'static Catalog,
    ) -> Result<SettingsInstance, Error> {
        let view = SettingsView::colour_history_window(model, style, catalog);
        let window = create_fixed_window(client, dpi, catalog.text(HISTORY_TITLE))?;
        // A short work area shortens the window; its list gives the height up.
        let asked = DpiScale::from_dots_per_inch(dpi).physical_to_logical(client.height());
        let height = asked.clamp(MINIMUM_HEIGHT, HISTORY_SIZE.height);
        window.handle().set_fixed_size(HISTORY_SIZE.width as u32, height as u32);
        SettingsInstance::with_window(render_device, client, window, view)
    }

    /// The converter window: the settings window's frame, without a maximize
    /// box, sizing from its edges down to its minimum, as `memory` last left
    /// the converter, showing `prefill` when an answer opens it.
    pub(super) fn converter(
        render_device: &RenderDevice,
        (client, dpi): (ScreenRectangle, u32),
        (model, style): (SettingsModel, BarStyle),
        catalog: &'static Catalog,
        opens: (ConverterMemory, Option<&Prefill>),
    ) -> Result<SettingsInstance, Error> {
        let view = SettingsView::converter_window(model, style, catalog, opens);
        let window = create_fixed_window(client, dpi, catalog.text(CONVERTER_TITLE))?;
        let minimum = CONVERTER_MINIMUM_SIZE;
        window.handle().set_minimum_size(minimum.width as u32, minimum.height as u32);
        SettingsInstance::with_window(render_device, client, window, view)
    }

    /// The modules history window: the settings window's frame, without a
    /// maximize box, sizing from its edges down to its minimum.
    pub(super) fn modules_history(
        render_device: &RenderDevice,
        (client, dpi): (ScreenRectangle, u32),
        (model, style): (SettingsModel, BarStyle),
        catalog: &'static Catalog,
    ) -> Result<SettingsInstance, Error> {
        let view = SettingsView::modules_history_window(model, style, catalog);
        let window = create_fixed_window(client, dpi, catalog.text(MODULES_HISTORY_TITLE))?;
        let minimum = MODULES_HISTORY_MINIMUM_SIZE;
        window.handle().set_minimum_size(minimum.width as u32, minimum.height as u32);
        SettingsInstance::with_window(render_device, client, window, view)
    }

    /// The window with an update's notes, `face`: the settings window's frame
    /// at a size it keeps.
    pub(super) fn update_details(
        render_device: &RenderDevice,
        (client, dpi): (ScreenRectangle, u32),
        (model, style): (SettingsModel, BarStyle),
        catalog: &'static Catalog,
        face: DetailsFace,
    ) -> Result<SettingsInstance, Error> {
        let window = create_fixed_window(client, dpi, &face.title)?;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let kept = [client.width(), client.height()].map(|side| scale.physical_to_logical(side) as u32);
        window.handle().set_fixed_size(kept[0], kept[1]);
        let view = SettingsView::update_window(model, style, catalog, face);
        SettingsInstance::with_window(render_device, client, window, view)
    }

    /// The instance over `window`, its surface at the client's size as the
    /// window reports it.
    fn with_window(
        render_device: &RenderDevice,
        client: ScreenRectangle,
        window: Window,
        mut view: SettingsView,
    ) -> Result<SettingsInstance, Error> {
        let handle = window.handle();
        let dpi = handle.dpi();
        let size = fallback_size(handle.client_size(), client);
        let surface =
            render_device.create_window_surface(handle, size, dpi, SurfaceOpacity::Opaque)?;
        let opened = logical_size(size, dpi);
        view.set_size(opened);
        Ok(SettingsInstance {
            handle,
            surface,
            view,
            dpi,
            opened,
            _window: window,
            icon: OwnWindowIcon::default(),
        })
    }

    /// Give the window its own icon for its scale.
    pub(super) fn follow_own_icon(&mut self, render_device: &RenderDevice) {
        self.icon.follow(self.handle, self.dpi, render_device);
    }

    /// Draw the window and its caret.
    pub(super) fn draw(
        &mut self,
        render_device: &RenderDevice,
        palette: &Palette,
        motion_scale: MotionScale,
    ) -> Result<(), Error> {
        let mut painter = SettingsPainter {
            view: &mut self.view,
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

    /// Follow the client's size and scale as the window reports them now.
    pub(super) fn sync_size(&mut self) -> Result<(), Error> {
        if self.handle.is_minimized() {
            return Ok(());
        }
        let size = self.handle.client_size();
        let dpi = self.handle.dpi();
        self.resize(size, dpi)
    }

    /// Take a new client size and scale.
    pub(super) fn resize(&mut self, size: PhysicalSize, dpi: u32) -> Result<(), Error> {
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        self.surface.resize(size, dpi)?;
        self.dpi = dpi;
        self.view.set_size(logical_size(size, dpi));
        Ok(())
    }
}

/// A physical size in DIPs at `dpi`.
fn logical_size(size: PhysicalSize, dpi: u32) -> LogicalSize {
    let scale = DpiScale::from_dots_per_inch(dpi);
    LogicalSize {
        width: scale.physical_to_logical(size.width as i32),
        height: scale.physical_to_logical(size.height as i32),
    }
}

/// The client size the window reports, or the one asked for while it
/// reports none.
pub(super) fn fallback_size(reported: PhysicalSize, asked: ScreenRectangle) -> PhysicalSize {
    if reported.width > 0 && reported.height > 0 {
        return reported;
    }
    PhysicalSize {
        width: asked.width().max(1) as u32,
        height: asked.height().max(1) as u32,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::fallback_size;
    use crate::platform::{PhysicalSize, ScreenRectangle};

    #[test]
    fn a_size_the_window_does_not_report_falls_back_to_the_one_asked_for() {
        let asked = ScreenRectangle {
            left: 0,
            top: 0,
            right: 960,
            bottom: 680,
        };
        let size = |width, height| PhysicalSize { width, height };
        assert_eq!(fallback_size(size(800, 600), asked), size(800, 600));
        assert_eq!(fallback_size(size(800, 0), asked), size(960, 680));
        assert_eq!(fallback_size(size(0, 600), asked), size(960, 680));
    }
}
