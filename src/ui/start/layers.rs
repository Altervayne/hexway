//! What moves in Start, as the layer scene the compositor realizes: the page
//! (two slots, so a flip fades the old page out while the new one comes in),
//! the hover veils (two slots, crossfading from control to control), the power
//! menu, the corridor sweep on the divider at every open, and the caret, which
//! blinks and then holds still 5 s after the last key. Everything else is the
//! base frame. What moved since the last scene is kept in `motion`.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::drag::Spot;
use super::geometry::{PAGE_BLEED, SEARCH_HEIGHT};
use super::motion::Veil;
use super::tab_panel::PILL_HEIGHT;
use super::{Start, Target};
use crate::config::{BarStyle, StartItem};
use crate::render::theme::{HOVER_VEIL_ON_PLATE, HOVER_VEIL_ON_SURFACE, Palette};
use crate::render::{
    Easing, LayerKey, LayerMotion, LayerScene, LayerSpec, LogicalPoint, LogicalRect, MotionScale,
    Timing,
};

pub(super) const PAGE_KEYS: [LayerKey; 2] = [LayerKey(1), LayerKey(2)];
pub(super) const VEIL_KEYS: [LayerKey; 2] = [LayerKey(3), LayerKey(4)];
pub(super) const MENU_KEY: LayerKey = LayerKey(5);
const SWEEP_KEY: LayerKey = LayerKey(6);
const CARET_KEY: LayerKey = LayerKey(7);
/// A tip under the account's name or a side panel item, or over Gear and
/// Power.
pub(super) const TIP_KEY: LayerKey = LayerKey(19);

/// The page slides this far as it changes.
const PAGE_SLIDE: f32 = 16.0;
/// The caret holds still this long after the last key.
const CARET_STEADY_AFTER: Duration = Duration::from_secs(5);

impl Start {
    /// The scene for this frame. One-shot motions are spent here.
    pub(super) fn build_scene(&mut self, palette: &Palette) -> LayerScene {
        let geometry = self.geometry();
        let scale = self.motion.scale;
        let mut layers = Vec::new();
        let page_bounds = page_layer_bounds(geometry.body, geometry.column);
        let showing_home = !self.in_results();

        // The pages.
        let flip = self.motion.flip.take();
        if let Some(forward) = flip {
            let exit = if forward { -PAGE_SLIDE } else { PAGE_SLIDE };
            self.motion.old_page = Some(LogicalRect {
                left: page_bounds.left + exit,
                right: page_bounds.right + exit,
                ..page_bounds
            });
        }
        let slot = self.motion.page_slot;
        if let Some(old) = self.motion.old_page {
            let spec = LayerSpec::painted(PAGE_KEYS[1 - slot], old, false).with_opacity(0.0);
            let motion = if flip.is_some() {
                LayerMotion::Glide(Timing::new(83, Easing::Linear))
            } else {
                LayerMotion::None
            };
            layers.push(spec.with_motion(motion));
        }
        let current = LayerSpec::painted(PAGE_KEYS[slot], page_bounds, self.motion.page_dirty)
            .with_opacity(if showing_home { 1.0 } else { 0.0 });
        let motion = match flip {
            Some(forward) => LayerMotion::From {
                opacity: 0.0,
                offset: LogicalPoint {
                    x: if forward { PAGE_SLIDE } else { -PAGE_SLIDE },
                    y: 0.0,
                },
                timing: Timing::new(150, Easing::Decelerate),
            },
            None => LayerMotion::None,
        };
        layers.push(current.with_motion(motion));
        self.motion.page_dirty = false;
        self.moving_layers(&mut layers);
        self.cue_layers(&mut layers);

        // The hover veils.
        let dragging = self.arrange.drag.is_some() || self.arrange.tab_drag.is_some();
        // The side panel stays the same through results.
        let on_side = self.hover.is_some_and(|target| self.side_veil(target).is_some());
        let veil = self
            .hover_veil()
            .filter(|_| (showing_home || on_side) && self.pressed.is_none() && !dragging);
        self.motion.hover(veil);
        let changed = std::mem::take(&mut self.motion.veil_changed);
        let veil_spec = |key, veil: Veil, opacity_on: bool, motion| {
            let strength = if veil.on_plate {
                HOVER_VEIL_ON_PLATE
            } else {
                HOVER_VEIL_ON_SURFACE
            };
            LayerSpec::solid(key, palette.hover_veil, veil.bounds, veil.radius)
                .with_opacity(if opacity_on { strength } else { 0.0 })
                .with_motion(motion)
        };
        let fade_out = LayerMotion::Glide(Timing::new(150, Easing::Linear));
        if let Some(old) = self.motion.old_veil {
            let motion = if changed { fade_out } else { LayerMotion::None };
            layers.push(veil_spec(
                VEIL_KEYS[1 - self.motion.veil_slot],
                old,
                false,
                motion,
            ));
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
            layers.push(veil_spec(
                VEIL_KEYS[self.motion.veil_slot],
                current,
                true,
                motion,
            ));
        }

        self.edge_layers(&mut layers, palette);
        self.overlay_layers(&mut layers, palette);

        // The power menu and a context menu.
        let opened = std::mem::take(&mut self.motion.menu_opened);
        self.context_layers(&mut layers, opened);
        if self.power_menu_open {
            let bounds = self.power_menu_bounds();
            let margin = super::draw::MENU_MARGIN;
            let layer = LogicalRect {
                left: bounds.left - margin,
                top: bounds.top - margin,
                right: bounds.right + margin,
                bottom: bounds.bottom + margin,
            };
            let spec = LayerSpec::painted(MENU_KEY, layer, self.motion.menu_dirty);
            let motion = if opened && self.confirm.is_none() {
                LayerMotion::From {
                    opacity: 0.0,
                    offset: LogicalPoint { x: 0.0, y: 0.0 },
                    timing: Timing::new(83, Easing::Linear),
                }
            } else {
                LayerMotion::None
            };
            layers.push(spec.with_motion(motion));
        }
        self.motion.menu_dirty = false;
        if let Some((_, panel)) = &self.account.tip_drawn {
            let margin = crate::ui::hover_card::CARD_MARGIN;
            let bounds = LogicalRect {
                left: panel.left - margin,
                top: panel.top - margin,
                right: panel.right + margin,
                bottom: panel.bottom + margin,
            };
            layers.push(LayerSpec::painted(TIP_KEY, bounds, true));
        }
        self.picker_layers(&mut layers, palette);
        self.ask_layers(&mut layers, palette);

        // The corridor sweep on the column's divider, once per open.
        let divider = LogicalRect {
            top: SEARCH_HEIGHT,
            bottom: SEARCH_HEIGHT + 1.0,
            ..geometry.column
        };
        let sweep = LayerSpec::solid(SWEEP_KEY, palette.accent, divider, 0.0)
            .with_opacity(0.0)
            .with_motion(LayerMotion::Sweep {
                grow: Timing::new(200, Easing::Decelerate),
                fade: Timing::new(300, Easing::Accelerate),
                generation: self.motion.open_generation,
            });
        layers.push(sweep);

        // The caret.
        if let Some(rect) = self.motion.caret_rect {
            let (color, opacity) = match self.style {
                BarStyle::Premium => (palette.accent, 1.0),
                BarStyle::Console => (palette.accent, 0.8),
            };
            let motion = match self.motion.caret_blink {
                Some(half_period) if scale == MotionScale::Full => LayerMotion::Blink {
                    half_period,
                    steady_after: CARET_STEADY_AFTER,
                    generation: self.motion.caret_generation,
                },
                _ => LayerMotion::None,
            };
            layers.push(
                LayerSpec::solid(CARET_KEY, color, rect, 0.0)
                    .with_opacity(opacity)
                    .with_motion(motion),
            );
        }
        let shown = self.spinner_hosts();
        self.motion.loading.place(&mut layers, &shown);
        LayerScene { layers }
    }

    /// Which drawers' waiting icons get spinners: the base, the page showing
    /// on Home, and the folder's panel.
    pub(super) fn spinner_hosts(&self) -> impl Fn(Option<LayerKey>, LogicalRect) -> bool + use<> {
        let page = PAGE_KEYS[self.motion.page_slot];
        let home = !self.in_results();
        move |host, _| match host {
            Some(key) if PAGE_KEYS.contains(&key) => home && key == page,
            _ => true,
        }
    }

    /// The veil for the hovered control, if it takes one. A tile or a group,
    /// on the page or in a tab, takes it over the rect it is drawn in, and a
    /// tab's pill, "More tabs" and "+" over their pills, not the band.
    pub(super) fn hover_veil(&self) -> Option<Veil> {
        let target = self.hover?;
        let bounds = match target {
            Target::Pill(index, tab) => self.strip_of(index)?.pill(tab)?,
            Target::MoreTabs(index) => self.strip_of(index)?.more.as_ref()?.0,
            Target::AddTab(index) => self.strip_of(index)?.plus?,
            _ => match (target.spot(), self.side_veil(target)) {
                (Some(spot), _) => self.veiled_place(spot)?,
                (None, Some(side)) => side,
                (None, None) => self.hits.iter().find(|(_, hit)| *hit == target)?.0,
            },
        };
        let console = self.style == BarStyle::Console;
        let pill = if console { 0.0 } else { PILL_HEIGHT / 2.0 };
        let (radius, on_plate) = match target {
            Target::Tile(_) | Target::Inner(..) => (if console { 0.0 } else { 8.0 }, true),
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
        Some(Veil {
            bounds,
            radius,
            on_plate,
        })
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
}

/// The page layer, and the clip the page draws in: the grid body with its
/// bleed above and below, and the grid column's full width for the page-flip
/// zones in its margins.
pub(super) fn page_layer_bounds(body: LogicalRect, column: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: column.left,
        top: body.top - PAGE_BLEED,
        right: column.right,
        bottom: body.bottom + PAGE_BLEED,
    }
}
