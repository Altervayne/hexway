//! The status panels' chrome, in the popup family: premium a raised gradient
//! with a glass lip and a subtle outline, console a flat chamfered plate with
//! a strong frame and two corner brackets that take the accent while the
//! panel holds the focus. On a docked bar the panel sits flush on the band:
//! no margin on that side, and a 24 DIP accent seam under the element it
//! opened from; premium also squares its corners there and leaves out its
//! outline, as Start does. Its shadow falls in
//! an 8 DIP margin on the other sides. Over glass `panel_glass` draws its
//! ground and its edge.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use crate::config::{BarStyle, DockEdge};
use crate::render::theme::{GlassPanel, Palette};
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, LogicalSize, RenderContext, Shadow,
    Shape,
};
use crate::ui::start::{PREMIUM_RADIUS, corner_strip, panel_shape};

/// Room around a panel for its shadow.
pub const PANEL_MARGIN: f32 = 8.0;
const SEAM_LENGTH: f32 = 24.0;
const BRACKET_ARM: f32 = 8.0;
const BRACKET_INSET: f32 = 4.0;

/// Where a panel sits against the bar it opened from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PanelFrame {
    /// The side flush against a docked bar.
    pub flush: Option<DockEdge>,
    /// The seam's centre along that side, from the panel's own start.
    pub seam: Option<f32>,
    /// The panel holds the focus.
    pub focused: bool,
    /// What it draws with while its window has glass, else opaque.
    pub glass: Option<Rc<GlassPanel>>,
}

impl PanelFrame {
    fn margin(&self, side: DockEdge) -> f32 {
        if self.flush == Some(side) { 0.0 } else { PANEL_MARGIN }
    }

    /// The margins above and below together, for fitting a height.
    pub fn margins_across(&self) -> f32 {
        self.margin(DockEdge::Top) + self.margin(DockEdge::Bottom)
    }

    /// The window's size around a panel of `panel`.
    pub fn window_size(&self, panel: LogicalSize) -> LogicalSize {
        LogicalSize {
            width: panel.width + self.margin(DockEdge::Left) + self.margin(DockEdge::Right),
            height: panel.height + self.margin(DockEdge::Top) + self.margin(DockEdge::Bottom),
        }
    }

    /// Where a panel of `panel` sits in its window.
    pub fn panel_rect(&self, panel: LogicalSize) -> LogicalRect {
        let (left, top) = (self.margin(DockEdge::Left), self.margin(DockEdge::Top));
        LogicalRect {
            left,
            top,
            right: left + panel.width,
            bottom: top + panel.height,
        }
    }

    /// Where the panel sits in a window of `window`, as `window_size` gives
    /// it.
    pub(super) fn panel_inside(&self, window: LogicalSize) -> LogicalRect {
        LogicalRect {
            left: self.margin(DockEdge::Left),
            top: self.margin(DockEdge::Top),
            right: window.width - self.margin(DockEdge::Right),
            bottom: window.height - self.margin(DockEdge::Bottom),
        }
    }

    /// The shadow, the fill and the lip, under the panel's content.
    pub(in crate::ui) fn draw_under(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        style: BarStyle,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        if let Some(glass) = &self.glass {
            return self.draw_glass_ground(context, bounds, glass);
        }
        context.draw_shadow(
            &[panel_shape(style, bounds)],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 2.0 },
                blur: 8.0,
                color: palette.shadow_key,
            },
        )?;
        match style {
            BarStyle::Premium => {
                let fill = Fill::VerticalGradient {
                    top: palette.raised_top,
                    bottom: palette.raised_bottom,
                };
                context.fill_shape(&panel_shape(style, bounds), fill)?;
                if let Some(edge) = self.flush {
                    context.with_clip(corner_strip(bounds, edge), |context| {
                        context.fill_shape(&Shape::Rect(bounds), fill)
                    })?;
                }
                if self.flush != Some(DockEdge::Top) {
                    let pixel = context.dpi_scale().device_pixel();
                    let lip = LogicalRect {
                        left: bounds.left + PREMIUM_RADIUS,
                        top: bounds.top + pixel,
                        right: bounds.right - PREMIUM_RADIUS,
                        bottom: bounds.top + pixel * 2.0,
                    };
                    context.fill_rect(lip, palette.glass_lip)?;
                }
                Ok(())
            }
            BarStyle::Console => {
                context.fill_shape(&panel_shape(style, bounds), Fill::Solid(palette.surface_raised))
            }
        }
    }

    /// The outline or frame, the console's brackets, and the seam, over the
    /// panel's content.
    pub(in crate::ui) fn draw_over(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        style: BarStyle,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let pixel = context.dpi_scale().device_pixel();
        let edge_colour = match style {
            BarStyle::Premium => palette.stroke_subtle,
            BarStyle::Console => palette.stroke_strong,
        };
        match (style, self.flush) {
            _ if self.glass.is_some() => {
                self.glass.iter().try_for_each(|glass| self.draw_glass_edge(context, bounds, glass))?;
            }
            (BarStyle::Console, _) | (BarStyle::Premium, None) => {
                context.outline_shape(&panel_shape(style, bounds), edge_colour)?;
            }
            (BarStyle::Premium, Some(edge)) => {
                let open = outer_part(bounds, corner_strip(bounds, edge), edge);
                context.with_clip(open, |context| {
                    context.outline_shape(&panel_shape(style, bounds), edge_colour)
                })?;
                for side in square_sides(corner_strip(bounds, edge), edge, pixel) {
                    context.fill_rect(side, edge_colour)?;
                }
            }
        }
        if style == BarStyle::Console {
            let colour = if self.focused {
                palette.accent.with_alpha(0.7)
            } else {
                palette.stroke_strong
            };
            for arm in brackets(bounds, pixel) {
                context.fill_rect(arm, colour)?;
            }
        }
        if let (Some(edge), Some(center)) = (self.flush, self.seam) {
            context.fill_rect(seam(bounds, edge, center, pixel), palette.accent)?;
        }
        Ok(())
    }
}

/// The panel less the strip along its flush side.
fn outer_part(bounds: LogicalRect, strip: LogicalRect, edge: DockEdge) -> LogicalRect {
    match edge {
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
    }
}

/// The two sides running straight on through the square corners.
fn square_sides(strip: LogicalRect, edge: DockEdge, pixel: f32) -> [LogicalRect; 2] {
    if edge.is_horizontal() {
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
    }
}

/// The console's two corner brackets, top right and bottom left.
fn brackets(bounds: LogicalRect, pixel: f32) -> [LogicalRect; 4] {
    let (right, top) = (bounds.right - BRACKET_INSET, bounds.top + BRACKET_INSET);
    let (left, bottom) = (bounds.left + BRACKET_INSET, bounds.bottom - BRACKET_INSET);
    [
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
    ]
}

/// The seam on the flush side, centred `center` along it.
fn seam(bounds: LogicalRect, edge: DockEdge, center: f32, pixel: f32) -> LogicalRect {
    let (start, end) = (center - SEAM_LENGTH / 2.0, center + SEAM_LENGTH / 2.0);
    match edge {
        DockEdge::Bottom => LogicalRect {
            left: bounds.left + start,
            top: bounds.bottom - pixel,
            right: bounds.left + end,
            bottom: bounds.bottom,
        },
        DockEdge::Top => LogicalRect {
            left: bounds.left + start,
            top: bounds.top,
            right: bounds.left + end,
            bottom: bounds.top + pixel,
        },
        DockEdge::Left => LogicalRect {
            left: bounds.left,
            top: bounds.top + start,
            right: bounds.left + pixel,
            bottom: bounds.top + end,
        },
        DockEdge::Right => LogicalRect {
            left: bounds.right - pixel,
            top: bounds.top + start,
            right: bounds.right,
            bottom: bounds.top + end,
        },
    }
}
