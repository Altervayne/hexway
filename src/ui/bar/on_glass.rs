//! The bar's grounds, plates and light while its window has glass: the tint
//! over the blur, thinned on a lens where nothing is written, the wash of
//! light at the head, the rim round a plate, the line along a bar's inner
//! edge and the beam under a smoked dock. The glass itself lies under what is
//! drawn, so the frame says where its plates are. A hexagon has none: the
//! glass is cut to round plates alone, and it keeps the material's opaque
//! colours.

// Submodules.
#[cfg(test)]
mod app_entries_picture_tests;
#[cfg(test)]
mod app_entries_words_tests;
#[cfg(test)]
mod app_name_reads_tests;
#[cfg(test)]
mod dock_reads_tests;
#[cfg(test)]
mod hidden_dock_tests;
#[cfg(test)]
mod key_focus_picture_tests;
#[cfg(test)]
mod notch_count_tests;
#[cfg(test)]
mod notch_moves_tests;
#[cfg(test)]
mod notch_picture_tests;
#[cfg(test)]
mod notch_tests;
#[cfg(test)]
mod on_glass_tests;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod spread_tests;
mod strip;

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
#[cfg(test)]
pub(in crate::ui) use picture_tests::{png, wallpaper};
pub(super) use strip::draw_glass_strip;
use strip::{clear_runs, thinned};
use super::Bar;
use super::layout::{BarLayout, Container, ContainerKind, IslandShape, PlacedElement};
use super::metrics::ISLAND_RADIUS;
use super::spec::{BarLook, ModuleKind};
use super::window_list::{ButtonContent, CallKind, OVERFLOW_KEY};
use crate::render::theme::{CallShares, GlassBar, GlassFinish, HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE};
use crate::render::{Color, Error as RenderError, Fill, GlassCorners, GlassPlate, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, ShapeAxis, Stop};
use crate::ui::widget::WidgetState;

/// Where the light at the head of a plate has gone, of its height.
const PLATE_WASH: f32 = 0.46;
/// Where the rim is down to its sides' strength, and rises again to its foot.
const RIM_SIDES: (f32, f32) = (0.32, 0.70);
/// The beam's height, how far it reaches past the dock's plate, and where
/// along it the light has risen.
const BEAM: f32 = 2.0;
const BEAM_PAST: f32 = 12.0;
const BEAM_RISEN: f32 = 0.12;

// ###########
// # The bar #
// ###########

impl Bar {
    /// Draw on glass from the next frame on, in `glass`, or on the ground of
    /// its form again.
    pub fn set_glass(&mut self, glass: Option<Rc<GlassBar>>) {
        self.glass = glass;
    }

    /// Whether another window draws the ground this bar stands on, and what
    /// hangs from it: the bar then draws none, wants no glass, and leaves its
    /// free middle to that window.
    pub fn set_ground_lent(&mut self, lent: bool) {
        self.ground_lent = lent;
    }

    /// The tint along the bar's ground on `glass`: a lens thins where nothing
    /// is written. Empty where it is one tint throughout.
    pub fn glass_tint(&self, glass: &GlassBar) -> Vec<Stop> {
        let bounds = LogicalRect { left: 0.0, top: 0.0, right: self.bar_size.width, bottom: self.bar_size.height };
        let runs = || clear_runs(&self.layout, bounds, self.spec.reserved_middle);
        glass.thin.map(|thin| thinned(&runs(), bounds, glass.tint, thin)).unwrap_or_default()
    }

    /// Whether the last frame was drawn on glass.
    pub fn is_on_glass(&self) -> bool {
        self.glass.is_some()
    }

    /// Where the last frame wants glass under it, in the window's DIPs.
    pub fn glass_plates(&self) -> Vec<GlassPlate> {
        if self.ground_lent {
            return Vec::new();
        }
        let layout = self.stepped().unwrap_or(self.shown());
        layout.containers.iter().filter_map(glass_plate).collect()
    }

    /// How strong the veil over a hovered `element` is, `rests_on_plate` when
    /// it has a plate at rest. Over glass none lies on what is open or calls:
    /// its text has no more to give.
    pub(super) fn veil_strength(&self, element: &PlacedElement, rests_on_plate: bool) -> f32 {
        let Some(glass) = self.glass.as_deref() else {
            return if rests_on_plate { HOVER_VEIL_ON_PLATE } else { HOVER_VEIL_ON_SURFACE };
        };
        if self.state_for(element).open || (element.kind == ModuleKind::WindowList && self.is_lit(element.path.item)) {
            return 0.0;
        }
        if rests_on_plate { glass.rest.alpha } else { glass.hovered.alpha }
    }

    /// Whether the window button or row `key` holds a plate of its own: open,
    /// or calling.
    fn is_lit(&self, key: u64) -> bool {
        if key == OVERFLOW_KEY {
            let inside = self.overflow_slots();
            return self.window_list.shown().slots.iter().any(|slot| inside.contains(&slot.key) && slot.badge.call.is_some());
        }
        match (self.window_list.child(key), self.window_list.slot(key)) {
            (Some((_, child)), _) => child.active || child.badge.call.is_some(),
            (None, Some(slot)) => slot.active || slot.badge.call.is_some(),
            (None, None) => false,
        }
    }
}

/// The glass under `container`: a strip's, a round island's or the dock's.
fn glass_plate(container: &Container) -> Option<GlassPlate> {
    let corners = match container.kind {
        ContainerKind::Strip => GlassCorners::SQUARE,
        ContainerKind::Island { shape: IslandShape::Round, .. } => GlassCorners::rounded(ISLAND_RADIUS),
        ContainerKind::DockPlate(dock) => GlassCorners::rounded(dock.radius()),
        ContainerKind::Island { .. } | ContainerKind::GroupPlate => return None,
    };
    Some(GlassPlate::over(container.bounds, corners))
}

// ##########
// # Plates #
// ##########

impl<'look> BarLook<'look> {
    /// The plate of what is open, held or playing.
    pub(in crate::ui) fn held_plate(&self) -> Color {
        self.glass.map_or(self.palette.surface_control, |glass| glass.open)
    }

    pub(in crate::ui) fn pressed_plate(&self) -> Color {
        self.glass.map_or(self.palette.surface_pressed, |glass| glass.open)
    }

    /// The plate a field stands on at rest.
    pub(in crate::ui) fn field_plate(&self) -> Color {
        self.glass.map_or(self.palette.surface_raised, |glass| glass.rest)
    }

    /// The look of what stands on a plate: over glass its text takes the main
    /// ink. A dock's palette is solved for its own clearer glass, plates and
    /// all.
    pub(super) fn on_plate(&self) -> BarLook<'look> {
        let raised = self.glass.filter(|_| !self.spec.is_dock()).map(|glass| &glass.raised);
        BarLook { palette: raised.unwrap_or(self.palette), ..*self }
    }

    /// Draw the plate a button has at rest. Over glass it gives way to the
    /// `held` one, as the two would add up.
    pub(super) fn draw_rest_plate(&self, context: &mut RenderContext<'_>, shape: &Shape, held: WidgetState) -> Result<(), RenderError> {
        if self.glass.is_some() && (held.open || held.pressed) {
            return Ok(());
        }
        context.fill_shape(shape, Fill::Solid(self.palette.plate_rest))
    }

    /// `state` for a button that shows a call's plate when `calling`: over
    /// glass no other plate lies with it.
    pub(super) fn beside_call(&self, state: WidgetState, calling: bool) -> WidgetState {
        if self.glass.is_some() && calling && self.attention.plate() { WidgetState::default() } else { state }
    }

    /// What `kind` lays under a button's text over glass; the dock has no
    /// text to spare.
    pub(super) fn call_shares(&self, kind: CallKind) -> Option<CallShares> {
        self.glass.filter(|_| !self.spec.is_dock()).map(|glass| kind.shares(&glass.calls))
    }

    /// The ring behind a dock's icon that calls as `kind` over glass, whose
    /// own colour takes the hue from a mark.
    pub(super) fn dock_ring(&self, kind: CallKind) -> Option<Color> {
        self.glass.map(|glass| match kind {
            CallKind::Error => glass.rings.error,
            CallKind::Attention => glass.rings.attention,
            CallKind::Paused => glass.rings.paused,
        })
    }

    /// The colour of the mark of `kind` under a dock's icon: the ink beside a
    /// ring, which says the kind.
    pub(super) fn dock_mark(&self, kind: CallKind) -> Color {
        if self.glass.is_some() { self.palette.text_primary } else { kind.color(self.palette) }
    }

    /// The colour the breath of `kind` rises in.
    pub(super) fn breath_colour(&self, kind: CallKind) -> Color {
        self.call_shares(kind).map_or(kind.color(self.palette), |shares| shares.breath_colour)
    }

    /// How far the breath of `kind` rises over its plate.
    pub(super) fn breath_peak(&self, kind: CallKind) -> f32 {
        self.call_shares(kind).map_or(kind.breath_peak(), |shares| shares.breath)
    }
}

/// Whether `content` stands on a plate of its own in `state`.
pub(super) fn stands_on_plate(content: &ButtonContent<'_>, state: WidgetState) -> bool {
    state.hovered
        || state.pressed
        || state.open
        || match content {
            ButtonContent::Slot { slot, .. } => slot.active || slot.attention || slot.hive.is_some() || slot.badge.call.is_some(),
            ButtonContent::Child(child) => child.active || child.badge.call.is_some(),
            ButtonContent::Overflow { .. } => true,
            ButtonContent::Placeholder => false,
        }
}

// ###########
// # Grounds #
// ###########

/// The outlines glass lies under in `layout`, for the shadows that must not
/// show through it.
pub(super) fn glass_outlines(layout: &BarLayout) -> impl Iterator<Item = Shape> {
    layout.containers.iter().filter_map(glass_plate).map(|plate| Shape::RoundedRect { bounds: plate.bounds, radius: plate.corners.top_left })
}

/// The shadow a dock's `plates` float on, `share` of it. It has the room the
/// window is cut to and no more, since the rest would take clicks: 12 DIPs
/// beside the plate and 9 above.
pub(super) fn draw_float(context: &mut RenderContext<'_>, plates: &[Shape], glass: &GlassBar, share: f32) -> Result<(), RenderError> {
    let [float, close] = glass.finish.shadows.map(|color| color.with_alpha(color.alpha * share));
    let shadow = |distance: f32, blur: f32, color: Color| Shadow { offset: LogicalPoint { x: 0.0, y: distance }, blur, color };
    context.draw_shadow_in_clips(plates, shadow(5.0, 10.0, float))?;
    context.draw_shadow_in_clips(plates, shadow(2.0, 5.0, close))
}

/// A plate of glass over `bounds`: its tint, the `sheen` at its head and its
/// rim.
pub(super) fn draw_glass_plate(
    context: &mut RenderContext<'_>,
    (bounds, radius): (LogicalRect, f32),
    (tint, sheen): (Color, Color),
    glass: &GlassBar,
) -> Result<(), RenderError> {
    let outline = Shape::RoundedRect { bounds, radius };
    let clear = sheen.with_alpha(0.0);
    context.fill_shape(&outline, Fill::Solid(tint))?;
    context.fill_shape_through(&outline, ShapeAxis::Vertical, &[(0.0, sheen), (PLATE_WASH, clear), (1.0, clear)])?;
    draw_glass_rim(context, &outline, &glass.finish)
}

/// The rim round `outline`: brightest at its head, faint along its sides.
pub(in crate::ui) fn draw_glass_rim(context: &mut RenderContext<'_>, outline: &Shape, finish: &GlassFinish) -> Result<(), RenderError> {
    let [top, side, foot] = finish.rim;
    context.rim_shape(outline, &[(0.0, top), (RIM_SIDES.0, side), (RIM_SIDES.1, side), (1.0, foot)])
}

/// An island on glass.
pub(super) fn draw_glass_island(context: &mut RenderContext<'_>, bounds: LogicalRect, glass: &GlassBar) -> Result<(), RenderError> {
    draw_glass_plate(context, (bounds, ISLAND_RADIUS), (glass.tint, glass.island_sheen), glass)
}

/// The dock's plate, and under it, on the screen's edge, a smoked dock's
/// beam.
pub(super) fn draw_glass_dock(
    context: &mut RenderContext<'_>,
    (bounds, radius): (LogicalRect, f32),
    glass: &GlassBar,
) -> Result<(), RenderError> {
    draw_glass_plate(context, (bounds, radius), (glass.dock_tint, glass.finish.plate_sheen), glass)?;
    let Some([sides, middle]) = glass.finish.beam else {
        return Ok(());
    };
    let foot = context.bar_size().height;
    let beam = LogicalRect { left: bounds.left - BEAM_PAST, right: bounds.right + BEAM_PAST, top: foot - BEAM, bottom: foot };
    let out = sides.with_alpha(0.0);
    let stops = [(0.0, out), (BEAM_RISEN, sides), (0.5, middle), (1.0 - BEAM_RISEN, sides), (1.0, out)];
    context.fill_shape_through(&Shape::Rect(beam), ShapeAxis::Horizontal, &stops)
}
