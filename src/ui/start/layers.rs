//! What moves in Start, as the layer scene the compositor realizes: the page
//! (two slots, so a flip fades the old page out while the new one comes in),
//! the hover veils (`layers_veil`), the power menu (in and out as a menu),
//! the account's tips (fading in and out), the corridor sweep on the
//! divider at every open, and the caret, which blinks and then holds still 5 s
//! after the last key. Everything else is the base frame. What moved since the
//! last scene is kept in `motion`.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::Start;
use super::geometry::{PAGE_BLEED, SEARCH_HEIGHT};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Easing, LayerKey, LayerMotion, LayerScene, LayerSpec, LogicalPoint, LogicalRect, MotionScale,
    Timing,
};
use crate::ui::motion::{HOVER, MENU};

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
        self.motion.page_shows(self.page_content_shows());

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
        let reflow_started = std::mem::take(&mut self.motion.reflow_started);
        self.moving_layers(&mut layers, reflow_started);
        self.cue_layers(&mut layers);

        // The hover veils, here or above an open group's panel.
        let veils_at = layers.len();
        self.edge_layers(&mut layers, palette);
        let group_reflow_started = std::mem::take(&mut self.motion.group_reflow_started);
        self.overlay_layers(&mut layers, palette, group_reflow_started);
        self.veil_layers(&mut layers, palette, showing_home, veils_at);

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
            // It rises from the foot it opens over.
            let motion = if opened && self.confirm.is_none() {
                LayerMotion::From {
                    opacity: 0.0,
                    offset: LogicalPoint { x: 0.0, y: MENU.enter_distance() },
                    timing: MENU.enter,
                }
            } else {
                LayerMotion::None
            };
            layers.push(spec.with_motion(motion).with_leave(MENU.exit));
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
            let arrive = LayerMotion::From { opacity: 0.0, offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: HOVER.enter };
            layers.push(LayerSpec::painted(TIP_KEY, bounds, true).with_motion(arrive).with_leave(HOVER.exit));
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

    /// Whether the page layer shows the page's content: results and All apps
    /// paint it empty.
    pub(super) fn page_content_shows(&self) -> bool {
        !self.in_results() && self.arrange.all_apps.is_none()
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
