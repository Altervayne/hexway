//! Drawing the hub: the raised panel and its border, the search row with the
//! query or placeholder and a still caret, the divider, the rows in a clipped
//! viewport with the selection plate and its accent rail, the scroll thumb
//! while the list overflows, and the seam toward a docked bar.

// -- Crate Imports --
use super::{Hub, ROW_HEIGHT, SEARCH_ROW_HEIGHT};
use crate::config::DockEdge;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};

/// The prompt shown in the search row while the query is empty.
const SEARCH_PLACEHOLDER: &str = "Search";
/// Where the query starts, and where row labels start.
const QUERY_LEFT: f32 = 16.0;
const ROW_TEXT_LEFT: f32 = 24.0;
/// The caret: 2 x 20, one DIP after the last glyph.
const CARET_WIDTH: f32 = 2.0;
const CARET_HEIGHT: f32 = 20.0;
const CARET_GAP: f32 = 1.0;
/// The selection plate's inset from the panel sides and its radius; the rail
/// inside it.
const PLATE_INSET: f32 = 8.0;
const PLATE_RADIUS: f32 = 6.0;
const RAIL_LEFT: f32 = 12.0;
const RAIL_WIDTH: f32 = 3.0;
const RAIL_HEIGHT: f32 = 16.0;
const RAIL_RADIUS: f32 = 1.5;
/// The scroll thumb: its width, its gap from the right edge, its inset from
/// the viewport's ends, and its shortest length.
const THUMB_WIDTH: f32 = 3.0;
const THUMB_RIGHT_GAP: f32 = 3.0;
const THUMB_TRACK_INSET: f32 = 4.0;
const THUMB_MINIMUM_LENGTH: f32 = 24.0;
/// The seam's length along the hub's edge.
const SEAM_LENGTH: f32 = 24.0;

impl Hub {
    /// Draw the hub in the colours of `palette`. Rows outside the viewport are
    /// culled; a row half scrolled out keeps only its visible part as its hit
    /// area.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let size = context.bar_size();
        let pixel = context.dpi_scale().device_pixel();
        let panel = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: size.width,
            bottom: size.height,
        };
        context.fill_rect(panel, palette.surface_raised)?;
        self.draw_search_row(context, palette, size.width)?;
        context.fill_rect(
            LogicalRect {
                top: SEARCH_ROW_HEIGHT,
                bottom: SEARCH_ROW_HEIGHT + pixel,
                ..panel
            },
            palette.stroke_subtle,
        )?;

        let viewport = LogicalRect {
            top: SEARCH_ROW_HEIGHT + pixel,
            ..panel
        };
        self.viewport_height = viewport.height().max(0.0);
        // Clamp the scroll against the live viewport, so a resize or a shortened
        // list never leaves the view scrolled past the end.
        self.scroll_offset = self
            .scroll_offset
            .clamp(0.0, self.maximum_scroll(self.viewport_height));
        self.draw_rows(context, palette, viewport)?;
        self.draw_scroll_thumb(context, palette, viewport)?;

        context.outline_shape(&Shape::Rect(panel), palette.stroke_subtle)?;
        self.draw_seam(context, palette, panel, pixel)
    }

    fn draw_search_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        width: f32,
    ) -> Result<(), RenderError> {
        let row = LogicalRect {
            left: QUERY_LEFT,
            top: 0.0,
            right: width - QUERY_LEFT,
            bottom: SEARCH_ROW_HEIGHT,
        };
        // The caret leads the placeholder and follows the query.
        let (text, color, text_row, caret_left) = if self.query.is_empty() {
            let after_caret = LogicalRect {
                left: QUERY_LEFT + CARET_WIDTH + CARET_GAP * 2.0,
                ..row
            };
            let placeholder = palette.text_tertiary;
            (
                SEARCH_PLACEHOLDER,
                placeholder,
                after_caret,
                QUERY_LEFT + CARET_GAP,
            )
        } else {
            let measured = context.measure_text(&self.query, TextStyle::Search).width;
            let caret_left = QUERY_LEFT + measured + CARET_GAP;
            (self.query.as_str(), palette.text_primary, row, caret_left)
        };
        context.draw_text(
            text,
            TextStyle::Search,
            text_row,
            color,
            TextAlignment::Leading,
        )?;
        let caret_left = caret_left.min(row.right - CARET_WIDTH);
        let middle = SEARCH_ROW_HEIGHT / 2.0;
        context.fill_rect(
            LogicalRect {
                left: caret_left,
                top: middle - CARET_HEIGHT / 2.0,
                right: caret_left + CARET_WIDTH,
                bottom: middle + CARET_HEIGHT / 2.0,
            },
            palette.accent,
        )
    }

    fn draw_rows(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        viewport: LogicalRect,
    ) -> Result<(), RenderError> {
        let scroll_offset = self.scroll_offset;
        let selected = self.selected;
        let pressed = self.pressed_row;
        let items = &self.items;
        let filtered = &self.filtered;
        let mut row_placement = Vec::new();

        context.with_clip(viewport, |context| {
            for (filtered_index, &item_index) in filtered.iter().enumerate() {
                let row_top = viewport.top - scroll_offset + filtered_index as f32 * ROW_HEIGHT;
                let row = LogicalRect {
                    top: row_top,
                    bottom: row_top + ROW_HEIGHT,
                    ..viewport
                };
                if row.bottom <= viewport.top || row.top >= viewport.bottom {
                    continue;
                }
                // Only the visible part of a row answers the pointer.
                row_placement.push((
                    filtered_index,
                    LogicalRect {
                        top: row.top.max(viewport.top),
                        bottom: row.bottom.min(viewport.bottom),
                        ..row
                    },
                ));

                if filtered_index == selected {
                    let wash = if pressed == Some(filtered_index) {
                        palette.accent_wash_strong
                    } else {
                        palette.accent_wash
                    };
                    let plate = Shape::RoundedRect {
                        bounds: LogicalRect {
                            left: row.left + PLATE_INSET,
                            right: row.right - PLATE_INSET,
                            ..row
                        },
                        radius: PLATE_RADIUS,
                    };
                    context.fill_shape(&plate, Fill::Solid(wash))?;
                    let middle = row.top + ROW_HEIGHT / 2.0;
                    let rail = Shape::RoundedRect {
                        bounds: LogicalRect {
                            left: row.left + RAIL_LEFT,
                            top: middle - RAIL_HEIGHT / 2.0,
                            right: row.left + RAIL_LEFT + RAIL_WIDTH,
                            bottom: middle + RAIL_HEIGHT / 2.0,
                        },
                        radius: RAIL_RADIUS,
                    };
                    context.fill_shape(&rail, Fill::Solid(palette.accent))?;
                }
                let label = LogicalRect {
                    left: row.left + ROW_TEXT_LEFT,
                    right: row.right - ROW_TEXT_LEFT,
                    ..row
                };
                context.draw_text(
                    &items[item_index].label,
                    TextStyle::Body,
                    label,
                    palette.text_primary,
                    TextAlignment::Leading,
                )?;
            }
            Ok(())
        })?;
        self.row_placement = row_placement;
        Ok(())
    }

    /// A still thumb at the right edge while the list overflows: its length is
    /// the visible share of the list, its position the scrolled share.
    fn draw_scroll_thumb(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        viewport: LogicalRect,
    ) -> Result<(), RenderError> {
        let content_height = self.filtered.len() as f32 * ROW_HEIGHT;
        let maximum_scroll = self.maximum_scroll(self.viewport_height);
        if maximum_scroll <= 0.0 || content_height <= 0.0 {
            return Ok(());
        }
        let track_top = viewport.top + THUMB_TRACK_INSET;
        let track_length = (viewport.height() - THUMB_TRACK_INSET * 2.0).max(0.0);
        let length = (track_length * self.viewport_height / content_height)
            .max(THUMB_MINIMUM_LENGTH)
            .min(track_length);
        let top = track_top + (track_length - length) * self.scroll_offset / maximum_scroll;
        let right = viewport.right - THUMB_RIGHT_GAP;
        let thumb = Shape::RoundedRect {
            bounds: LogicalRect {
                left: right - THUMB_WIDTH,
                top,
                right,
                bottom: top + length,
            },
            radius: THUMB_WIDTH / 2.0,
        };
        context.fill_shape(&thumb, Fill::Solid(palette.stroke_strong))
    }

    /// A one-pixel accent line on the edge facing a docked bar, centred under
    /// the mark.
    fn draw_seam(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        panel: LogicalRect,
        pixel: f32,
    ) -> Result<(), RenderError> {
        let Some(seam) = self.seam else {
            return Ok(());
        };
        let (start, end) = (
            seam.center - SEAM_LENGTH / 2.0,
            seam.center + SEAM_LENGTH / 2.0,
        );
        let line = match seam.edge {
            DockEdge::Bottom => LogicalRect {
                left: start,
                top: panel.bottom - pixel,
                right: end,
                bottom: panel.bottom,
            },
            DockEdge::Top => LogicalRect {
                left: start,
                top: panel.top,
                right: end,
                bottom: panel.top + pixel,
            },
            DockEdge::Left => LogicalRect {
                left: panel.left,
                top: start,
                right: panel.left + pixel,
                bottom: end,
            },
            DockEdge::Right => LogicalRect {
                left: panel.right - pixel,
                top: start,
                right: panel.right,
                bottom: end,
            },
        };
        context.fill_rect(line, palette.accent)
    }
}
