//! Start while its window has glass: the glass lies under the panel, so the
//! panel says where that is and lays a tint in place of its gradient, the
//! side panel set back by the same tint once more. On the side flush against
//! a docked bar the shape runs on past the window, so its corners are square
//! there and no rim crosses to the bar. What stands on a plate takes the main
//! ink; what opens over Start's own content, and every small plate laid over
//! a tile, stays opaque. A chamfered Start has no glass.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::panel_shape::{flush_corners, flush_shape};
use crate::config::{BarStyle, DockEdge};
use crate::render::theme::{GlassPanel, Palette};
use crate::render::{Error as RenderError, Fill, GlassPlate, LogicalRect, RenderContext};
use crate::ui::bar::draw_glass_rim;
use crate::ui::start::Start;
use crate::ui::start::geometry::StartGeometry;

/// What Start draws with on glass; none on an opaque ground.
pub(in crate::ui::start) type Ground = Option<Rc<GlassPanel>>;

impl Start {
    /// Whether Start may stand on glass in its style.
    pub fn takes_glass(&self) -> bool {
        self.style == BarStyle::Premium
    }

    /// Draw on glass from the next frame on, in `glass`, or on an opaque
    /// ground again. Every layer paints again when that changes.
    pub fn set_glass(&mut self, glass: Ground) {
        if self.glass != glass {
            self.glass = glass;
            self.motion.ground_changed();
        }
    }

    /// Where Start wants glass under it, in its frame's DIPs: the panel, less
    /// the notch's bite.
    pub fn glass_plate(&self) -> GlassPlate {
        GlassPlate { bite: self.notch_bite(), ..GlassPlate::over(self.geometry().frame, flush_corners(self.flush_edge)) }
    }

    /// The side the panel sits flush on against a docked bar, if any.
    pub fn flush_edge(&self) -> Option<DockEdge> {
        self.flush_edge
    }

    /// The colours of what is drawn on Start's own ground, `palette` being
    /// the opaque ones.
    pub(super) fn ground_palette(&self, palette: &Palette) -> Palette {
        self.glass.as_deref().map_or(*palette, |glass| glass.palette)
    }

    /// The glass `palette` draws on: none for what stands on an opaque ground.
    pub(super) fn glass_under(&self, palette: &Palette) -> Option<&GlassPanel> {
        self.glass.as_deref().filter(|_| palette.surface_raised.alpha < 1.0)
    }

    /// `palette` for what stands on a plate of its ground while that is `lit`.
    pub(super) fn plate_palette<'a>(&'a self, palette: &'a Palette, lit: bool) -> &'a Palette {
        self.glass_under(palette).filter(|_| lit).map_or(palette, |glass| &glass.raised)
    }

    /// `palette` for what is laid over other content, on an opaque plate.
    pub(super) fn solid_palette<'a>(&'a self, palette: &'a Palette) -> &'a Palette {
        self.glass_under(palette).map_or(palette, |glass| &glass.opaque)
    }

    /// Of what stands at `places`, what the grid's dots would show through:
    /// all of it on glass, whose plates are no more than tints.
    pub(super) fn seen_through(&self, palette: &Palette, places: impl Iterator<Item = LogicalRect>) -> Vec<LogicalRect> {
        if self.glass_under(palette).is_some() { places.collect() } else { Vec::new() }
    }

    /// The panel's ground on `glass`: its tint, and the side panel set back.
    pub(super) fn draw_glass_panel(&self, context: &mut RenderContext<'_>, geometry: StartGeometry, glass: &GlassPanel) -> Result<(), RenderError> {
        let shape = flush_shape(geometry.frame, self.flush_edge);
        context.fill_shape(&shape, Fill::Solid(glass.palette.surface_raised))?;
        context.with_clip(geometry.side, |context| context.fill_shape(&shape, Fill::Solid(glass.aside)))
    }

    pub(super) fn draw_glass_edge(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, glass: &GlassPanel) -> Result<(), RenderError> {
        draw_glass_rim(context, &flush_shape(bounds, self.flush_edge), &glass.finish)
    }
}
