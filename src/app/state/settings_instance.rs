//! The settings window while it is open: its window and surface on the shared
//! device, its ui state, and the scale it draws at. Created on open where it
//! will live, at that screen's scale, and dropped on close; field order is
//! drop order, so the surface releases before the window is destroyed.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::error::Error;
use crate::locale::Catalog;
use crate::platform::{
    OwnIcon, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_settings_window,
    icon_sides,
};
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, LogicalSize, MotionScale, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::copy::HEXWAY_SETTINGS;
use crate::ui::{
    SETTINGS_MINIMUM_SIZE, SettingsModel, SettingsPainter, SettingsView, paint_own_icon,
};

/// The settings window and what backs it.
pub(super) struct SettingsInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) view: SettingsView,
    pub(super) dpi: u32,
    pub(super) _window: Window,
    /// After the window: an icon outlives the window showing it.
    icon: Option<IconMade>,
    /// The icon shown before the current one, kept until the next change, so
    /// it is never destroyed while the posted change to the new one waits.
    _retired: Option<IconMade>,
}

/// The window's own icon, and the scale and colours it was drawn for.
struct IconMade {
    _icon: OwnIcon,
    dpi: u32,
    palette: Palette,
}

impl SettingsInstance {
    /// Create the window, hidden, its client at `client` on a screen of
    /// `dpi`, and its surface at the client's size as the window reports it.
    pub(super) fn new(
        render_device: &RenderDevice,
        client: ScreenRectangle,
        dpi: u32,
        (model, style): (SettingsModel, BarStyle),
        catalog: &'static Catalog,
    ) -> Result<SettingsInstance, Error> {
        let window = create_settings_window(client, dpi, catalog.text(HEXWAY_SETTINGS))?;
        let handle = window.handle();
        handle.set_minimum_size(
            SETTINGS_MINIMUM_SIZE.width as u32,
            SETTINGS_MINIMUM_SIZE.height as u32,
        );
        let dpi = handle.dpi();
        let size = fallback_size(handle.client_size(), client);
        let surface =
            render_device.create_window_surface(handle, size, dpi, SurfaceOpacity::Opaque)?;
        let mut view = SettingsView::new(model, style, catalog);
        view.set_size(logical_size(size, dpi));
        Ok(SettingsInstance {
            handle,
            surface,
            view,
            dpi,
            _window: window,
            icon: None,
            _retired: None,
        })
    }

    /// Give the window its own icon, drawn again when its scale or the colours
    /// changed since. Without one it keeps the generic icon.
    pub(super) fn follow_own_icon(&mut self, render_device: &RenderDevice, palette: &Palette) {
        let made = self.icon.as_ref().map(|made| (made.dpi, made.palette));
        if icon_current(made, self.dpi, palette) {
            return;
        }
        let (small, big) = icon_sides(self.dpi);
        let draw = |side| {
            render_device
                .draw_pixels(side, self.dpi, |context| paint_own_icon(context, palette))
                .ok()
        };
        let icon = draw(small)
            .zip(draw(big))
            .and_then(|(small, big)| OwnIcon::new(&small, &big));
        if let Some(icon) = &icon {
            icon.set_on(self.handle);
        }
        let made = icon.map(|icon| IconMade {
            _icon: icon,
            dpi: self.dpi,
            palette: *palette,
        });
        swap_in(&mut self.icon, &mut self._retired, made);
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

/// Whether an icon drawn for `made` (its scale and colours) still fits a
/// window at `dpi` in `palette`.
fn icon_current(made: Option<(u32, Palette)>, dpi: u32, palette: &Palette) -> bool {
    made.is_some_and(|(made_dpi, made_palette)| made_dpi == dpi && made_palette == *palette)
}

/// Show `new` in place of `current`, which is kept as `retired` until the next
/// change; a failed draw (`None`) keeps the icon shown now.
fn swap_in<Icon>(current: &mut Option<Icon>, retired: &mut Option<Icon>, new: Option<Icon>) {
    if let Some(new) = new {
        *retired = current.replace(new);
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
fn fallback_size(reported: PhysicalSize, asked: ScreenRectangle) -> PhysicalSize {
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
    use super::{fallback_size, icon_current, swap_in};
    use crate::platform::{PhysicalSize, ScreenRectangle};
    use crate::render::theme::Palette;

    #[test]
    fn the_icon_is_drawn_again_for_a_new_scale_or_palette_and_the_old_one_retires() {
        let corridor = Palette::CORRIDOR;
        assert!(!icon_current(None, 96, &corridor));
        assert!(icon_current(Some((96, corridor)), 96, &corridor));
        assert!(!icon_current(Some((96, corridor)), 144, &corridor));
        let mut other = corridor;
        other.accent = corridor.surface_base;
        assert!(!icon_current(Some((96, corridor)), 96, &other));
        let (mut current, mut retired) = (Some(1), Some(0));
        swap_in(&mut current, &mut retired, Some(2));
        assert_eq!((current, retired), (Some(2), Some(1)));
        swap_in(&mut current, &mut retired, None);
        assert_eq!(
            (current, retired),
            (Some(2), Some(1)),
            "a failed draw keeps both"
        );
    }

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
