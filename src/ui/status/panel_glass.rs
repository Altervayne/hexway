//! A status panel while its window has glass: the glass lies under the panel,
//! so the panel says where that is, casts its shadow beside it alone and lays
//! a tint in place of its gradient. On the side flush against a docked bar the
//! shape runs on past the window, so its corners are square there and no rim
//! crosses to the bar. What stands on a plate of the panel takes the main ink,
//! and quick settings' foot is a wash of ink over the same tint. A chamfered
//! panel has no glass.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::chrome::PanelFrame;
use super::panel::StatusPanel;
use crate::render::theme::{GlassPanel, Palette};
use crate::render::{Color, Error as RenderError, Fill, GlassPlate, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape};
use crate::ui::bar::draw_glass_rim;
use crate::ui::start::{flush_corners, flush_shape};

impl PanelFrame {
    /// The colours of what is drawn on the panel's own ground.
    pub(super) fn ground_palette<'a>(&'a self, palette: &'a Palette) -> &'a Palette {
        self.glass.as_deref().map_or(palette, |glass| &glass.palette)
    }

    /// The colours of what stands on a plate of the panel while that is `lit`,
    /// `palette` being the ground's.
    pub(super) fn plate_palette<'a>(&'a self, palette: &'a Palette, lit: bool) -> &'a Palette {
        self.glass.as_deref().filter(|_| lit).map_or(palette, |glass| &glass.raised)
    }

    /// The panel at `bounds` on glass, and what its foot is washed with.
    pub(super) fn glass_foot(&self, bounds: LogicalRect) -> Option<(Shape, Color)> {
        self.glass.as_deref().map(|glass| (self.glass_shape(bounds), glass.well))
    }

    /// The panel's outline, run on past its flush side.
    fn glass_shape(&self, bounds: LogicalRect) -> Shape {
        flush_shape(bounds, self.flush)
    }

    /// The panel's ground on `glass`, its shadow beside it.
    pub(super) fn draw_glass_ground(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, glass: &GlassPanel) -> Result<(), RenderError> {
        let shape = self.glass_shape(bounds);
        let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 2.0 }, blur: 8.0, color: glass.palette.shadow_key };
        context.draw_shadow(&[shape], shadow)?;
        context.cut_out(&shape)?;
        context.fill_shape(&shape, Fill::Solid(glass.palette.surface_raised))
    }

    pub(super) fn draw_glass_edge(&self, context: &mut RenderContext<'_>, bounds: LogicalRect, glass: &GlassPanel) -> Result<(), RenderError> {
        draw_glass_rim(context, &self.glass_shape(bounds), &glass.finish)
    }
}

impl StatusPanel {
    /// Draw on glass from the next frame on, in `glass`, or on an opaque
    /// ground again.
    pub fn set_glass(&mut self, glass: Option<Rc<GlassPanel>>) {
        self.set_frame(PanelFrame { glass, ..self.frame() });
    }

    /// Where it wants glass under it, in the window's DIPs.
    pub fn glass_plate(&self) -> GlassPlate {
        let (frame, size) = (self.frame(), self.size());
        GlassPlate { bounds: frame.panel_inside(size), corners: flush_corners(frame.flush), bite: None }
    }
}
