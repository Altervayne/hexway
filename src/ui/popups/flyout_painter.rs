//! Drawing a window list surface with its layers: the surface itself is the
//! base frame, and each icon on its way gets a spinner above it. Nothing else
//! on these surfaces moves, so the painter lives for one frame.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LayerKey, LayerPainter, LayerScene, RenderContext};
use crate::ui::glyphs::LoadingBoxes;

/// Draws one frame of a window list surface.
pub struct FlyoutPainter<'a> {
    flyout: &'a WindowFlyout,
    palette: &'a Palette,
    loading: LoadingBoxes,
}

impl WindowFlyout {
    /// The painter for a frame of this surface, in `palette` or, on glass, in
    /// the glass's own.
    pub fn painter<'a>(&'a self, palette: &'a Palette) -> FlyoutPainter<'a> {
        FlyoutPainter {
            flyout: self,
            palette: self.panel_palette(palette),
            loading: LoadingBoxes::default(),
        }
    }
}

impl LayerPainter for FlyoutPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.flyout.draw(context, self.palette)?;
        self.loading.take_from(None, context);
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        let mut layers = Vec::new();
        self.loading.place(&mut layers, &|_, _| true);
        LayerScene { layers }
    }

    fn paint_layer(
        &mut self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
    ) -> Result<(), RenderError> {
        let ink = self.palette.text_secondary;
        self.loading
            .paint(key, context, ink, self.flyout.finish())
            .map(|_| ())
    }
}
