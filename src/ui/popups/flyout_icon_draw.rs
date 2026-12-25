//! Drawing a window list surface row's icon: one pixel to one pixel, the plate
//! while it is on its way, and the initial on the plate when it will not come.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment,
    TextStyle,
};
use crate::ui::glyphs::waits_for;
use crate::ui::start::{IconOf, drawn_keys};

impl WindowFlyout {
    /// A row's icon, one pixel to one pixel: the first of `icons` the device
    /// holds; else its plate while the first that may still come is on its
    /// way, which the surface's spinner turns above; else its initial on the
    /// plate.
    pub(super) fn draw_icon(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        icons: &[Option<&IconOf>],
        initial: char,
        head: LogicalRect,
        side: f32,
    ) -> Result<(), RenderError> {
        let middle = (head.top + head.bottom) / 2.0;
        let bounds = LogicalRect {
            left: head.left + 8.0,
            top: middle - side / 2.0,
            right: head.left + 8.0 + side,
            bottom: middle + side / 2.0,
        };
        let pixels = context.dpi_scale().logical_to_physical(side).max(1) as u32;
        // Each icon's own key first, then the earlier image a redrawn window's
        // icon is still shown by.
        let keys: Vec<u64> = icons.iter().flatten().flat_map(|of| drawn_keys(of, pixels)).collect();
        for key in &keys {
            if context.draw_image(*key, bounds, 1.0)? {
                return Ok(());
            }
        }
        let coming = keys.iter().copied().find(|key| !context.image_failed(*key));
        if coming.is_some_and(|key| waits_for(context, key, bounds)) {
            return context.fill_shape(
                &self.plate(bounds, (side * 0.22).round()),
                Fill::Solid(palette.surface_control),
            );
        }
        self.draw_initial(context, palette, initial, bounds)
    }

    /// `initial` on an icon plate in `bounds`, for an icon that will not come.
    pub(super) fn draw_initial(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        initial: char,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        context.fill_shape(
            &self.plate(bounds, (bounds.width() * 0.22).round()),
            Fill::Solid(palette.surface_control),
        )?;
        let style = if bounds.width() >= 32.0 {
            TextStyle::BodyStrong
        } else {
            TextStyle::CaptionStrong
        };
        context.draw_text(
            &initial.to_string(),
            style,
            bounds,
            self.raised_palette(palette).text_secondary,
            TextAlignment::Center,
        )
    }
}
