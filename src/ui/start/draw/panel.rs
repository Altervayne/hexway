//! Start's frame: premium is a raised gradient with a glass lip and a subtle
//! outline, its corners square on the side flush against a docked bar, where
//! the outline is left out; console is a flat chamfered plate with a strong
//! frame and two corner brackets. The side panel is recessed into the frame's
//! own shape beside the grid column, behind a one device pixel divider. The
//! seam marks where Start meets the docked bar, under the mark. The
//! elevation shadow is drawn separately, into the window beneath Start.

// -- Crate Imports --
use super::panel_shape::{PREMIUM_RADIUS, corner_strip, fill_panel_part, panel_shape};
use crate::config::{BarStyle, DockEdge};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape};
use crate::ui::start::Start;
use crate::ui::start::geometry::StartGeometry;

const SEAM_LENGTH: f32 = 24.0;
const BRACKET_ARM: f32 = 8.0;
const BRACKET_INSET: f32 = 4.0;

impl Start {
    /// The frame's fills under everything else: the grid column raised (with
    /// its glass lip on premium), the side panel recessed in `surface_base`
    /// following the frame's corners, and the one device pixel divider on
    /// the panel's grid-facing edge, the frame's full height.
    pub(super) fn draw_panel(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let bounds = geometry.frame;
        let pixel = context.dpi_scale().device_pixel();
        match (self.style, self.glass_under(palette)) {
            (_, Some(glass)) => self.draw_glass_panel(context, geometry, glass)?,
            (BarStyle::Premium, None) => {
                let fill = Fill::VerticalGradient {
                    top: palette.raised_top,
                    bottom: palette.raised_bottom,
                };
                context.fill_shape(&panel_shape(self.style, bounds), fill)?;
                if let Some(edge) = self.flush_edge {
                    // Square the corners on the flush side with the same
                    // gradient over the whole panel, clipped to that side.
                    context.with_clip(corner_strip(bounds, edge), |context| {
                        context.fill_shape(&Shape::Rect(bounds), fill)
                    })?;
                }
                if self.flush_edge != Some(DockEdge::Top) {
                    // The lip runs over the column, from a rounded corner or
                    // the divider to the other.
                    let column = geometry.column;
                    let inset = |edge: f32, frame_edge: f32| match edge == frame_edge {
                        true => PREMIUM_RADIUS,
                        false => 0.0,
                    };
                    context.fill_rect(
                        LogicalRect {
                            left: column.left + inset(column.left, bounds.left),
                            top: bounds.top + pixel,
                            right: column.right - inset(column.right, bounds.right),
                            bottom: bounds.top + pixel * 2.0,
                        },
                        palette.glass_lip,
                    )?;
                }
            }
            (BarStyle::Console, None) => context.fill_shape(
                &panel_shape(self.style, bounds),
                Fill::Solid(palette.surface_raised),
            )?,
        }
        if self.glass_under(palette).is_none() {
            fill_panel_part(context, self.style, self.flush_edge, bounds, geometry.side, palette.surface_base)?;
        }
        let scale = context.dpi_scale();
        let divider = match geometry.side.left == bounds.left {
            true => scale.snap(geometry.side.right) - pixel,
            false => scale.snap(geometry.side.left),
        };
        let ink = match self.style {
            BarStyle::Premium => palette.stroke_subtle,
            BarStyle::Console => palette.stroke_strong,
        };
        context.fill_rect(
            LogicalRect {
                left: divider,
                right: divider + pixel,
                ..bounds
            },
            ink,
        )
    }

    /// The panel's outline or frame, the console brackets, and the seam, over
    /// everything else.
    pub(super) fn draw_panel_edge(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let pixel = context.dpi_scale().device_pixel();
        match (self.style, self.flush_edge) {
            _ if self.glass_under(palette).is_some() => {
                self.glass_under(palette).map_or(Ok(()), |glass| self.draw_glass_edge(context, bounds, glass))?;
            }
            (BarStyle::Console, _) => {
                context.outline_shape(&panel_shape(self.style, bounds), palette.stroke_strong)?;
                self.draw_brackets(context, palette, bounds, pixel)?;
            }
            (BarStyle::Premium, None) => {
                context.outline_shape(&panel_shape(self.style, bounds), palette.stroke_subtle)?;
            }
            (BarStyle::Premium, Some(edge)) => {
                let strip = corner_strip(bounds, edge);
                let rest = match edge {
                    DockEdge::Bottom => LogicalRect {
                        bottom: strip.top,
                        ..bounds
                    },
                    DockEdge::Top => LogicalRect {
                        top: strip.bottom,
                        ..bounds
                    },
                    DockEdge::Left => LogicalRect {
                        left: strip.right,
                        ..bounds
                    },
                    DockEdge::Right => LogicalRect {
                        right: strip.left,
                        ..bounds
                    },
                };
                context.with_clip(rest, |context| {
                    context.outline_shape(
                        &panel_shape(BarStyle::Premium, bounds),
                        palette.stroke_subtle,
                    )
                })?;
                // The two sides run straight on through the square corners.
                let sides = if edge.is_horizontal() {
                    [
                        LogicalRect {
                            right: strip.left + pixel,
                            ..strip
                        },
                        LogicalRect {
                            left: strip.right - pixel,
                            ..strip
                        },
                    ]
                } else {
                    [
                        LogicalRect {
                            bottom: strip.top + pixel,
                            ..strip
                        },
                        LogicalRect {
                            top: strip.bottom - pixel,
                            ..strip
                        },
                    ]
                };
                for side in sides {
                    context.fill_rect(side, palette.stroke_subtle)?;
                }
            }
        }
        self.draw_seam(context, palette, bounds, pixel)
    }

    fn draw_brackets(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        pixel: f32,
    ) -> Result<(), RenderError> {
        let color = palette.accent.with_alpha(0.7);
        let (right, top) = (bounds.right - BRACKET_INSET, bounds.top + BRACKET_INSET);
        let (left, bottom) = (bounds.left + BRACKET_INSET, bounds.bottom - BRACKET_INSET);
        let arms = [
            LogicalRect {
                left: right - BRACKET_ARM,
                top,
                right,
                bottom: top + pixel,
            },
            LogicalRect {
                left: right - pixel,
                top,
                right,
                bottom: top + BRACKET_ARM,
            },
            LogicalRect {
                left,
                top: bottom - pixel,
                right: left + BRACKET_ARM,
                bottom,
            },
            LogicalRect {
                left,
                top: bottom - BRACKET_ARM,
                right: left + pixel,
                bottom,
            },
        ];
        for arm in arms {
            context.fill_rect(arm, color)?;
        }
        Ok(())
    }

    fn draw_seam(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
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
                top: bounds.bottom - pixel,
                right: end,
                bottom: bounds.bottom,
            },
            DockEdge::Top => LogicalRect {
                left: start,
                top: bounds.top,
                right: end,
                bottom: bounds.top + pixel,
            },
            DockEdge::Left => LogicalRect {
                left: bounds.left,
                top: start,
                right: bounds.left + pixel,
                bottom: end,
            },
            DockEdge::Right => LogicalRect {
                left: bounds.right - pixel,
                top: start,
                right: bounds.right,
                bottom: end,
            },
        };
        context.fill_rect(line, palette.accent)
    }
}
