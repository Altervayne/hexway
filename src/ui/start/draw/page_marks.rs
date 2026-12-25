//! The page's arranging marks: edit mode's grid, and the page-flip zones in
//! the grid column's gutters while a tile is dragged over the page.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_edit;
use crate::ui::start::Start;
use crate::ui::start::drag::{DragSource, DragTarget, DwellZone};
use crate::ui::start::start_copy::NEW_PAGE;

impl Start {
    /// The page-flip zones in the grid column's gutters while a tile is dragged
    /// over the page: back to the page before, on to the next, or a new page
    /// past the last one that holds other tiles.
    pub(super) fn draw_edge_zones(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let Some(drag) = self.arrange.drag.as_ref() else {
            return Ok(());
        };
        if drag.target != DragTarget::Page || drag.source == DragSource::Resize {
            return Ok(());
        }
        let last = self.page + 1 >= self.page_count();
        let count = self.current_items().len();
        let only_lifted =
            count == 1 && drag.item.page == self.page && drag.item.folder_index.is_none();
        let others = count > 0 && !only_lifted;
        let dwelling =
            |zone: fn(DwellZone) -> bool| drag.dwell.is_some_and(|dwell| zone(dwell.zone));
        // Drawn where they answer, inside Start: the grid column's gutters at
        // the height of the rows shown.
        let (left_zone, right_zone) = self.drag_frame().edge_zones();
        let inside = |zone: LogicalRect| LogicalRect {
            left: zone.left.max(0.0),
            right: zone.right.min(self.size.width),
            ..zone
        };
        if self.page > 0 {
            let bounds = inside(left_zone);
            let active = dwelling(|zone| zone == DwellZone::LeftEdge);
            self.draw_edge_zone(
                context,
                palette,
                bounds,
                true,
                active,
                &glyph_edit::CHEVRON_LEFT,
            )?;
        }
        if !last || others {
            let bounds = inside(right_zone);
            let active = dwelling(|zone| matches!(zone, DwellZone::RightEdge { .. }));
            let glyph = if last {
                &glyph_edit::PLUS
            } else {
                &glyph_edit::CHEVRON_RIGHT
            };
            self.draw_edge_zone(context, palette, bounds, false, active, glyph)?;
            if last {
                let label = self.text(NEW_PAGE);
                let width = context.measure_text(label, TextStyle::Label).width + 16.0;
                let middle = (bounds.top + bounds.bottom) / 2.0;
                let plate = LogicalRect {
                    left: bounds.left - 30.0 - width,
                    top: middle - 10.0,
                    right: bounds.left - 30.0,
                    bottom: middle + 10.0,
                };
                let palette = self.solid_palette(palette);
                context.fill_shape(
                    &Shape::RoundedRect {
                        bounds: plate,
                        radius: 4.0,
                    },
                    Fill::Solid(palette.surface_raised),
                )?;
                context.draw_text(
                    label,
                    TextStyle::Label,
                    plate,
                    palette.text_primary,
                    TextAlignment::Center,
                )?;
            }
        }
        Ok(())
    }

    fn draw_edge_zone(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        left_side: bool,
        active: bool,
        glyph: &'static Glyph,
    ) -> Result<(), RenderError> {
        let shade = palette.surface_base.with_alpha(0.78);
        let clear = palette.surface_base.with_alpha(0.0);
        let fill = if left_side {
            Fill::HorizontalGradient {
                left: shade,
                right: clear,
            }
        } else {
            Fill::HorizontalGradient {
                left: clear,
                right: shade,
            }
        };
        context.fill_shape(&Shape::Rect(bounds), fill)?;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let glyph_box = LogicalRect {
            left: bounds.left,
            top: middle - 8.0,
            right: bounds.right,
            bottom: middle + 8.0,
        };
        let color = if active {
            palette.text_primary
        } else {
            palette.text_tertiary
        };
        context.stroke_glyph(glyph, glyph_box, color, self.finish())
    }

    /// Edit mode's grid: small dots on the gutter crossings of the medium
    /// rhythm, from the gutter above the body to the one under its foot, or
    /// the console's crosses; none where they would sit on or under `bare`.
    pub(super) fn draw_edit_grid(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        body: LogicalRect,
        bare: &[LogicalRect],
    ) -> Result<(), RenderError> {
        let pixel = context.dpi_scale().device_pixel();
        let crossings = |length: f32| ((length + 8.0) / 96.0).floor() as usize;
        for column in 0..=crossings(body.width()) {
            for row in 0..=crossings(body.height()) {
                let x = body.left - 4.0 + column as f32 * 96.0;
                let y = body.top - 4.0 + row as f32 * 96.0;
                let covered = |rect: &LogicalRect| (rect.left..=rect.right).contains(&x) && (rect.top..=rect.bottom).contains(&y);
                if bare.iter().any(covered) {
                    continue;
                }
                match self.style {
                    BarStyle::Premium => {
                        let dot = LogicalRect {
                            left: x - 1.0,
                            top: y - 1.0,
                            right: x + 1.0,
                            bottom: y + 1.0,
                        };
                        context.fill_rect(dot, palette.stroke_strong)?;
                    }
                    BarStyle::Console => {
                        let across = LogicalRect {
                            left: x - 2.0,
                            top: y,
                            right: x + 3.0,
                            bottom: y + pixel,
                        };
                        let down = LogicalRect {
                            left: x,
                            top: y - 2.0,
                            right: x + pixel,
                            bottom: y + 3.0,
                        };
                        context.fill_rect(across, palette.stroke_strong)?;
                        context.fill_rect(down, palette.stroke_strong)?;
                    }
                }
            }
        }
        Ok(())
    }
}
