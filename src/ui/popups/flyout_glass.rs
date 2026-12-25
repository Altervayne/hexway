//! A window list surface while its window has glass: the glass lies under the
//! panel, so the surface says where that is, casts its shadow beside it alone
//! and lays a tint in place of its ground. What stands on a plate of the
//! panel takes the main ink, and a card's well and a hive's screens, opaque
//! themselves, keep the opaque colours. Only a round panel has glass: a
//! chamfered one stays as it is.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use crate::config::{BarStyle, DockEdge};
use crate::render::theme::{GlassPanel, Palette};
use crate::render::{Error as RenderError, Fill, GlassCorners, GlassPlate, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape};
use crate::ui::bar::{CallKind, CallPlate, call_fill, draw_glass_rim};

impl WindowFlyout {
    /// Draw on glass from the next frame on, in `glass`, or on an opaque
    /// ground again.
    pub fn set_glass(&mut self, glass: Option<Rc<GlassPanel>>) {
        self.glass = glass;
    }

    /// Whether its outline is one glass can be cut to.
    pub fn takes_glass(&self) -> bool {
        self.style == BarStyle::Premium
    }

    /// Where it wants glass under it, in the window's DIPs.
    pub fn glass_plate(&self) -> GlassPlate {
        GlassPlate { bounds: self.panel_rect(), corners: GlassCorners::rounded(self.panel_radius()), bite: None }
    }

    /// The colours of what is drawn on the panel's own ground.
    pub(super) fn panel_palette<'a>(&'a self, palette: &'a Palette) -> &'a Palette {
        self.glass.as_deref().map_or(palette, |glass| &glass.palette)
    }

    /// The colours of what stands on a plate of the panel.
    pub(super) fn raised_palette<'a>(&'a self, palette: &'a Palette) -> &'a Palette {
        self.glass.as_deref().map_or(palette, |glass| &glass.raised)
    }

    /// The colours of what stands on an opaque ground in the panel.
    pub(super) fn opaque_palette<'a>(&'a self, palette: &'a Palette) -> &'a Palette {
        self.glass.as_deref().map_or(palette, |glass| &glass.opaque)
    }

    /// The colours of the row at `index`, by whether it holds a plate.
    pub(super) fn row_palette<'a>(&'a self, palette: &'a Palette, index: usize) -> &'a Palette {
        let holds = self.selected == Some(index) || self.rows.get(index).is_some_and(calls);
        if holds { self.raised_palette(palette) } else { palette }
    }

    /// The panel's ground on `glass`, its shadow beside it.
    pub(super) fn draw_glass_ground(&self, context: &mut RenderContext<'_>, shape: &Shape, glass: &GlassPanel) -> Result<(), RenderError> {
        let ambient = Shadow { offset: LogicalPoint { x: 0.0, y: 0.0 }, blur: 1.0, color: glass.palette.shadow_ambient };
        context.draw_shadow(&[*shape], ambient)?;
        context.cut_out(shape)?;
        context.fill_shape(shape, Fill::Solid(glass.palette.surface_raised))?;
        draw_glass_rim(context, shape, &glass.finish)
    }

    /// Draw the plate of a call of `kind` in `head` on glass, framed while
    /// the row is `marked`: the mark's own plate would take from its text.
    pub(super) fn draw_glass_call(
        &self,
        context: &mut RenderContext<'_>,
        (kind, marked): (CallKind, bool),
        head: LogicalRect,
        glass: &GlassPanel,
    ) -> Result<(), RenderError> {
        let fill = call_fill(kind, kind.shares(&glass.calls), DockEdge::Bottom);
        let frame = marked.then_some(glass.palette.text_primary);
        crate::ui::bar::draw_call_plate(context, &self.plate(head, 6.0), CallPlate { fill, frame })
    }

    /// Whether the mark's plate gives way over glass to one the row at
    /// `index` has of its own, a call's or a name field's: text on both would
    /// lose its contrast.
    pub(super) fn own_plate_takes_mark(&self, index: usize) -> bool {
        self.glass.is_some() && self.rows.get(index).is_some_and(|row| calls(row) || matches!(row, FlyoutRow::Name(_)))
    }
}

/// Whether `row` holds the plate of a call.
fn calls(row: &FlyoutRow) -> bool {
    matches!(row, FlyoutRow::Window { badge, .. } | FlyoutRow::App { badge, .. } if badge.call.is_some())
}
