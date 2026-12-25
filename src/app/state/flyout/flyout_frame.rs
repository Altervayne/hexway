//! One frame of the window list surface or of the submenu beside it, on glass
//! when its window may have it, and taking what the window held once it hides.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::super::AppState;
use super::super::glass::{GlassSide, GlassStand, panel_glass};
use super::super::live_settings::LiveSettings;
use super::super::surface_exit::SurfaceId;
use crate::platform::PhysicalSize;
use crate::render::theme::{GlassPanel, Palette};
use crate::render::{Color, Error as RenderError, GlassStudio, MotionScale, Presence, RenderDevice, WindowSurface};
use crate::ui::WindowFlyout;

/// What a frame draws with.
pub(super) struct FlyoutFrame<'a> {
    pub(super) device: &'a RenderDevice,
    pub(super) motion: MotionScale,
    /// The opaque palette.
    palette: &'a Palette,
    /// The look on glass and what the glass comes from, while it may have any.
    glass: Option<(&'a Rc<GlassPanel>, &'a GlassStudio)>,
}

impl<'a> FlyoutFrame<'a> {
    pub(super) fn new(
        (device, motion): (&'a RenderDevice, MotionScale),
        settings: &'a LiveSettings,
        side: &'a GlassSide,
    ) -> FlyoutFrame<'a> {
        FlyoutFrame { device, motion, palette: &settings.palette, glass: panel_glass(settings, side) }
    }

    /// Draw `flyout` into its window, of `size` at `dpi`, and commit it.
    pub(super) fn draw(
        self,
        flyout: &mut WindowFlyout,
        (surface, stand): (&mut WindowSurface, &mut GlassStand),
        (size, dpi): (PhysicalSize, u32),
    ) -> Result<(), RenderError> {
        let glass = self.glass.filter(|_| flyout.takes_glass());
        stand.draw(surface, glass.map(|(_, studio)| studio), |surface, on| {
            surface.resize(size, dpi)?;
            flyout.set_glass(glass.filter(|_| on).map(|(look, _)| look.clone()));
            surface.draw_with_layers(self.device, Color::TRANSPARENT, self.motion, &mut flyout.painter(self.palette))?;
            Ok(flyout.glass_plate())
        })
    }
}

impl AppState {
    /// The window list surface hid: its presence goes to hidden, and its
    /// glass goes.
    pub(super) fn clear_flyout_presence(&mut self) {
        let cleared = self.flyout.surface.set_presence(Presence::Hidden, MotionScale::Off);
        let cleared = cleared.and_then(|()| self.put_panel_glass_away(SurfaceId::Flyout)).and_then(|()| self.flyout.surface.commit());
        if let Err(error) = cleared {
            self.note_render_failure("window list surface hide failed", &error);
        }
    }
}
