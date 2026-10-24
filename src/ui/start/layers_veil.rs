//! The hover veils on the compositor: two slots, crossfading from control to
//! control, over the rect the hovered control is drawn in. A veil over a
//! page's tile or the side panel sits among the page's layers; one over a
//! tile in an open group sits above the group's panel, which would hide it,
//! cut to the panel's body as its tiles are, and goes at once with the
//! group. A veil whose control moved under a resting pointer (a group's
//! tiles scrolling) snaps to it with no fade.

// -- Crate Imports --
use super::drag::Spot;
use super::geometry::PAGE_BLEED;
use super::layers::VEIL_KEYS;
use super::layers_arrange::OVERLAY_KEY;
use super::motion::Veil;
use super::tab_panel::PILL_HEIGHT;
use super::{Start, Target};
use crate::config::{BarStyle, StartItem};
use crate::render::theme::{HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE, Palette};
use crate::render::{Easing, LayerMotion, LayerSpec, LogicalPoint, LogicalRect, Timing};

impl Start {
    /// The hover veils of this frame, spent from the hover's bookkeeping:
    /// put at `at` among `layers`, or above an open group's panel for a
    /// tile of the group.
    pub(super) fn veil_layers(&mut self, layers: &mut Vec<LayerSpec>, palette: &Palette, showing_home: bool, at: usize) {
        let dragging = self.arrange.drag.is_some() || self.arrange.tab_drag.is_some();
        // The side panel stays the same through results.
        let on_side = self.hover.is_some_and(|target| self.side_veil(target).is_some());
        let veil = self
            .hover_veil()
            .filter(|_| (showing_home || on_side) && self.pressed.is_none() && !dragging);
        self.motion.hover(veil);
        let panel = layers.iter().position(|layer| layer.key == OVERLAY_KEY);
        // A snapped veil leaves no fade behind it, and a closed group takes
        // its tiles' veils with it.
        let snapped = std::mem::take(&mut self.motion.veil_snap);
        if snapped || (panel.is_none() && self.motion.old_veil.is_some_and(|old| old.in_group)) {
            self.motion.old_veil = None;
        }
        let changed = std::mem::take(&mut self.motion.veil_changed) && !snapped;
        let veil_spec = |key, veil: Veil, opacity_on: bool, motion| {
            let strength = if veil.on_plate { HOVER_VEIL_ON_PLATE } else { HOVER_VEIL_ON_SURFACE };
            LayerSpec::solid(key, palette.hover_veil, veil.bounds, veil.radius)
                .with_opacity(if opacity_on { strength } else { 0.0 })
                .with_motion(motion)
        };
        let mut veils = Vec::new();
        if let Some(old) = self.motion.old_veil {
            let motion = if changed { LayerMotion::Glide(Timing::new(150, Easing::Linear)) } else { LayerMotion::None };
            veils.push((veil_spec(VEIL_KEYS[1 - self.motion.veil_slot], old, false, motion), old.in_group));
        }
        if let Some(current) = self.motion.veil {
            let motion = if changed {
                LayerMotion::From {
                    opacity: 0.0,
                    offset: LogicalPoint { x: 0.0, y: 0.0 },
                    timing: Timing::new(83, Easing::Linear),
                }
            } else {
                LayerMotion::None
            };
            veils.push((veil_spec(VEIL_KEYS[self.motion.veil_slot], current, true, motion), current.in_group));
        }
        let (above, below): (Vec<_>, Vec<_>) = veils.into_iter().partition(|(_, in_group)| *in_group && panel.is_some());
        if let Some(panel) = panel {
            layers.splice(panel + 1..panel + 1, above.into_iter().map(|(spec, _)| spec));
        }
        layers.splice(at..at, below.into_iter().map(|(spec, _)| spec));
    }

    /// The veil for the hovered control, if it takes one. A tile or a group,
    /// on the page, in a tab or in an open group, takes it over the rect it
    /// is drawn in, and a tab's pill, "More tabs" and "+" over their pills,
    /// not the band.
    pub(super) fn hover_veil(&self) -> Option<Veil> {
        let target = self.hover?;
        let bounds = match target {
            Target::Pill(index, tab) => self.strip_of(index)?.pill(tab)?,
            Target::MoreTabs(index) => self.strip_of(index)?.more.as_ref()?.0,
            Target::AddTab(index) => self.strip_of(index)?.plus?,
            Target::FolderItem(index) => self.veiled_group_tile(index)?,
            _ => match (target.spot(), self.side_veil(target)) {
                (Some(spot), _) => self.veiled_place(spot)?,
                (None, Some(side)) => side,
                (None, None) => self.hits.iter().find(|(_, hit)| *hit == target)?.0,
            },
        };
        let console = self.style == BarStyle::Console;
        let pill = if console { 0.0 } else { PILL_HEIGHT / 2.0 };
        let (radius, on_plate) = match target {
            Target::Tile(_) | Target::Inner(..) | Target::FolderItem(_) => (if console { 0.0 } else { 8.0 }, true),
            // The shown tab's pill sits on its own plate, the others on the
            // bare surface.
            Target::Pill(index, tab) => (pill, self.shown_tab(index) == Some(tab)),
            Target::MoreTabs(_) | Target::AddTab(_) => (pill, false),
            Target::SideItem(_) | Target::SideIcon(..) | Target::SideMore => (if console { 0.0 } else { 6.0 }, false),
            Target::Gear | Target::Power | Target::PageDot(_) | Target::Account => {
                (if console { 0.0 } else { 6.0 }, false)
            }
            _ => return None,
        };
        let in_group = matches!(target, Target::FolderItem(_));
        Some(Veil { bounds, radius, on_plate, in_group })
    }

    /// Where the tile or group `spot` names is drawn, cut where the page's
    /// bleed ends and, in a tab, to its panel's well. A tab panel and a label
    /// act on no click, so they take no veil.
    fn veiled_place(&self, spot: Spot) -> Option<LogicalRect> {
        if !matches!(self.spot_item(spot)?, StartItem::Tile(_) | StartItem::Folder { .. }) {
            return None;
        }
        let foot = self.geometry().body.bottom + PAGE_BLEED;
        let place = self.spot_place(spot)?;
        let bounds = match spot.inner {
            None => LogicalRect {
                bottom: place.bottom.min(foot),
                ..place
            },
            Some(_) => {
                let well = self.strip_of(spot.index)?.well;
                LogicalRect {
                    left: place.left.max(well.left),
                    top: place.top.max(well.top),
                    right: place.right.min(well.right),
                    bottom: place.bottom.min(well.bottom).min(foot),
                }
            }
        };
        (bounds.right > bounds.left && bounds.bottom > bounds.top).then_some(bounds)
    }

    /// Where the open group's tile at `index` is drawn, cut to the group's
    /// body with its bleed; none for a tile out of the rows in view.
    fn veiled_group_tile(&self, index: usize) -> Option<LogicalRect> {
        let place = self.folder_item_rect(index).filter(|place| self.folder_slot_shown(*place))?;
        let body = self.folder_body_rect()?;
        let bounds = LogicalRect { top: place.top.max(body.top), bottom: place.bottom.min(body.bottom), ..place };
        (bounds.bottom > bounds.top).then_some(bounds)
    }
}
