//! What moves while Start is arranged, as layers above the page: the tiles of
//! a reflow sliding to their new places (an open group's above its panel),
//! a tile flying home, the rising fill
//! of a page-flip dwell, the scrim and the open folder's panel (which slides
//! in from the folder's side), the name field, and a context menu (which comes
//! in and fades out as a menu does). Each motion is a compositor animation
//! that ends; the layers go when what they show goes, a menu after its fade.

// -- Crate Imports --
use super::Start;
use super::drag::{DragTarget, DwellZone};
use super::draw::CONTEXT_MARGIN;
use super::geometry::SIDE_INSET;
use super::motion::ReflowTile;
use crate::render::theme::Palette;
use crate::render::{Easing, LayerKey, LayerMotion, LayerSpec, LogicalPoint, LogicalRect, Timing};
use crate::ui::motion::MENU;

pub(super) const SCRIM_KEY: LayerKey = LayerKey(8);
pub(super) const OVERLAY_KEY: LayerKey = LayerKey(9);
pub(super) const FIELD_KEY: LayerKey = LayerKey(10);
pub(super) const CONTEXT_KEY: LayerKey = LayerKey(11);
pub(super) const FLIGHT_KEY: LayerKey = LayerKey(12);
const EDGE_KEYS: [LayerKey; 2] = [LayerKey(13), LayerKey(14)];
/// One key for each tile a reflow can slide at once.
pub(super) const REFLOW_KEYS: [LayerKey; 32] = {
    let mut keys = [LayerKey(0); 32];
    let mut index = 0;
    while index < keys.len() {
        keys[index] = LayerKey(20 + index as u32);
        index += 1;
    }
    keys
};
/// One key for each tile of the open group in view, sliding above its panel.
pub(super) const GROUP_REFLOW_KEYS: [LayerKey; 12] = {
    let mut keys = [LayerKey(0); 12];
    let mut index = 0;
    while index < keys.len() {
        keys[index] = LayerKey(61 + index as u32);
        index += 1;
    }
    keys
};

/// Room around the folder's panel in its layer for its shadow.
const OVERLAY_MARGIN: f32 = 40.0;
/// Room around a tile in its own layer for its focus ring and marks.
const TILE_MARGIN: f32 = 8.0;

fn grown(rect: LogicalRect, margin: f32) -> LogicalRect {
    LogicalRect {
        left: rect.left - margin,
        top: rect.top - margin,
        right: rect.right + margin,
        bottom: rect.bottom + margin,
    }
}

fn offset_between(from: LogicalRect, to: LogicalRect) -> LogicalPoint {
    LogicalPoint {
        x: from.left - to.left,
        y: from.top - to.top,
    }
}

/// The slide of a reflow and of a flight home.
const SLIDE: Timing = Timing::new(150, Easing::Decelerate);

/// The layers of the reflow's tiles on the open group's panel, or on the page
/// when `in_group` is false, each keyed by its place in its set, so one set
/// starting never moves the other's keys; `started` slides them from where
/// they were.
fn reflow_layers(tiles: &[ReflowTile], in_group: bool, started: bool, layers: &mut Vec<LayerSpec>) {
    let keys: &[LayerKey] = if in_group { &GROUP_REFLOW_KEYS } else { &REFLOW_KEYS };
    let sliding = tiles.iter().filter(|tile| tile.group_tile.is_some() == in_group);
    for (key, tile) in keys.iter().zip(sliding) {
        let spec = LayerSpec::painted(*key, grown(tile.to, TILE_MARGIN), started);
        let motion = if started {
            LayerMotion::From {
                opacity: 1.0,
                offset: offset_between(tile.from, tile.to),
                timing: SLIDE,
            }
        } else {
            LayerMotion::None
        };
        layers.push(spec.with_motion(motion));
    }
}

impl Start {
    /// The tiles of a reflow on the page and a flight home, above the page.
    pub(super) fn moving_layers(&mut self, layers: &mut Vec<LayerSpec>, started: bool) {
        reflow_layers(&self.motion.reflow, false, started, layers);
        if let Some(flight) = &self.arrange.flight {
            let started = std::mem::take(&mut self.motion.flight_started);
            let spec = LayerSpec::painted(FLIGHT_KEY, grown(flight.to, TILE_MARGIN), started);
            let motion = if started {
                LayerMotion::From {
                    opacity: 1.0,
                    offset: offset_between(flight.from, flight.to),
                    timing: SLIDE,
                }
            } else {
                LayerMotion::None
            };
            layers.push(spec.with_motion(motion));
        }
    }

    /// The rising fill in a page-flip zone while the pointer dwells there.
    pub(super) fn edge_layers(&self, layers: &mut Vec<LayerSpec>, palette: &Palette) {
        let Some(drag) = &self.arrange.drag else {
            return;
        };
        if drag.target != DragTarget::Page {
            return;
        }
        let geometry = self.geometry();
        let body = geometry.body;
        let zone = |left: f32| LogicalRect {
            left,
            top: body.top,
            right: left + SIDE_INSET,
            bottom: body.bottom,
        };
        let dwelling = match drag.dwell.map(|dwell| dwell.zone) {
            Some(DwellZone::LeftEdge) => Some((EDGE_KEYS[0], zone(geometry.column.left))),
            Some(DwellZone::RightEdge { .. }) => {
                Some((EDGE_KEYS[1], zone(geometry.column.right - SIDE_INSET)))
            }
            _ => None,
        };
        if let Some((key, bounds)) = dwelling {
            let spec = LayerSpec::solid(key, palette.accent_wash_strong, bounds, 0.0)
                .with_motion(LayerMotion::Rise(Timing::new(600, Easing::Linear)));
            layers.push(spec);
        }
    }

    /// The scrim, the open folder's panel with its tiles of a reflow above it,
    /// and the name field.
    pub(super) fn overlay_layers(&mut self, layers: &mut Vec<LayerSpec>, palette: &Palette, started: bool) {
        let opened = std::mem::take(&mut self.motion.overlay_opened);
        let dirty = std::mem::take(&mut self.motion.overlay_dirty);
        if let Some(panel) = self.folder_panel_rect().filter(|_| !self.in_results()) {
            let scrim = palette.surface_base.with_alpha(0.72);
            layers.push(LayerSpec::solid(SCRIM_KEY, scrim, self.scrim_rect(), 0.0));
            let folder_above = self.open_folder_tile().is_some_and(|tile| panel.bottom <= tile.top);
            let spec =
                LayerSpec::painted(OVERLAY_KEY, grown(panel, OVERLAY_MARGIN), dirty || opened);
            let motion = if opened {
                LayerMotion::From {
                    opacity: 0.0,
                    offset: LogicalPoint {
                        x: 0.0,
                        y: if folder_above { 8.0 } else { -8.0 },
                    },
                    timing: Timing::new(150, Easing::Decelerate),
                }
            } else {
                LayerMotion::None
            };
            layers.push(spec.with_motion(motion));
            reflow_layers(&self.motion.reflow, true, started, layers);
        }
        if let Some(field) = self.name_field_rect() {
            layers.push(LayerSpec::painted(
                FIELD_KEY,
                grown(field, 4.0),
                self.motion.menu_dirty,
            ));
        }
    }

    /// The open context menu.
    pub(super) fn context_layers(&mut self, layers: &mut Vec<LayerSpec>, opened: bool) {
        let Some((mut plate, _)) = self.context_menu_layout() else {
            return;
        };
        // An open cascade paints in the menu's layer, beside it.
        if let Some((cascade, _, _)) = self.cascade_layout() {
            plate = LogicalRect {
                left: plate.left.min(cascade.left),
                top: plate.top.min(cascade.top),
                right: plate.right.max(cascade.right),
                bottom: plate.bottom.max(cascade.bottom),
            };
        }
        let spec = LayerSpec::painted(
            CONTEXT_KEY,
            grown(plate, CONTEXT_MARGIN),
            self.motion.menu_dirty,
        );
        // It comes in from where it opens: down from a point above it, up
        // from one below.
        let opens_down = self.arrange.menu.as_ref().is_none_or(|menu| plate.top >= menu.anchor.y);
        let travel = if opens_down { -MENU.enter_distance() } else { MENU.enter_distance() };
        let motion = if opened && self.confirm.is_none() {
            LayerMotion::From {
                opacity: 0.0,
                offset: LogicalPoint { x: 0.0, y: travel },
                timing: MENU.enter,
            }
        } else {
            LayerMotion::None
        };
        layers.push(spec.with_motion(motion).with_leave(MENU.exit));
    }
}
