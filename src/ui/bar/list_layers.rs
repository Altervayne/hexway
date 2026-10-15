//! The window list's compositor layers, above the hover veil: the active line,
//! which glides 150 ms between buttons on rounded plates and fades in place as
//! a hex-bar on console bars and stands down on a button whose lane shows its
//! app's progress, and one attention pulse per slot that wants
//! attention, three breaths once per transition into attention, resting
//! invisible. Nothing moves at rest.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::Bar;
use super::layout::PlacedElement;
use super::plates::plate_shape;
use super::spec::BarLook;
use super::window_list::{OVERFLOW_KEY, active_line_rect};
use crate::config::Detail;
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, Easing, Error as RenderError, Fill, LayerKey, LayerMotion, LayerSpec, LogicalPoint,
    LogicalRect, RenderContext, Shape, ShapeAxis, Timing,
};

const ACTIVE_SOLID_KEY: LayerKey = LayerKey(30);
const ACTIVE_PAINTED_KEY: LayerKey = LayerKey(31);
/// Pulse layers take keys with this bit set, one per slot, from its key.
const PULSE_KEY_BIT: u32 = 0x8000_0000;

const ARRIVE: Timing = Timing::new(83, Easing::Linear);
const GLIDE: Timing = Timing::new(150, Easing::Decelerate);
const LEAVE: Timing = Timing::new(150, Easing::Linear);
/// The pulse: accent from invisible to this opacity and back, three times.
const PULSE_PEAK: f32 = 0.12;
const PULSE_CYCLES: u32 = 3;
const PULSE_PERIOD: Duration = Duration::from_millis(900);

/// What the list's layers showed last.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ListLayers {
    active: Option<LogicalRect>,
    last_active: Option<LogicalRect>,
    /// The slots in attention, each with the generation its pulse plays under
    /// and the plate it covers.
    attention: Vec<(u64, u64, Shape)>,
    next_generation: u64,
}

impl Bar {
    /// Whether this bar draws its marks as hex-bars.
    fn hex_bars(&self) -> bool {
        self.spec.is_console() || self.spec.details.contains(Detail::HexBars)
    }

    /// The list's layers for this frame.
    pub(super) fn list_scene(&mut self, palette: &Palette, scale: DpiScale) -> Vec<LayerSpec> {
        let look = BarLook {
            palette,
            spec: &self.spec,
            catalog: self.catalog,
            floating: self.floating,
            attention: self.status.attention,
            badges: self.badge_look(),
        };
        let mut layers = Vec::new();

        // The active line: on the active slot's button, or on the overflow
        // tile when that slot is inside it. It stands down on a button whose
        // lane shows the app's progress.
        let active = self.window_list.shown().slots.iter().find(|slot| slot.active);
        let target = active.and_then(|slot| {
            let element = self
                .window_elements()
                .find(|element| element.path.item == slot.key)
                .or_else(|| {
                    self.window_elements()
                        .find(|element| element.path.item == OVERFLOW_KEY)
                })?;
            let lane_shown = element.path.item == slot.key && slot.badge.progress.is_some();
            (!lane_shown).then(|| active_line_rect(element.visual, self.spec.edge, scale))
        });
        let previous = self.list_layers.active;
        let changed = target != previous;
        self.list_layers.active = target;
        let still = |motion| if changed { motion } else { LayerMotion::None };
        let arrive = LayerMotion::From {
            opacity: 0.0,
            offset: LogicalPoint { x: 0.0, y: 0.0 },
            timing: ARRIVE,
        };
        let hex_bars = self.hex_bars();
        match (target, hex_bars) {
            (Some(rect), false) => {
                let motion = still(if previous.is_some() {
                    LayerMotion::Glide(GLIDE)
                } else {
                    arrive
                });
                layers.push(
                    LayerSpec::solid(ACTIVE_SOLID_KEY, palette.active_line, rect, 1.5)
                        .with_motion(motion),
                );
                self.list_layers.last_active = Some(rect);
            }
            (Some(rect), true) => {
                layers.push(
                    LayerSpec::painted(ACTIVE_PAINTED_KEY, rect, changed)
                        .with_motion(still(arrive)),
                );
                self.list_layers.last_active = Some(rect);
            }
            (None, _) => {
                if let Some(last) = self.list_layers.last_active {
                    let leaving = if hex_bars {
                        LayerSpec::painted(ACTIVE_PAINTED_KEY, last, false)
                    } else {
                        LayerSpec::solid(ACTIVE_SOLID_KEY, palette.active_line, last, 1.5)
                    };
                    layers.push(
                        leaving
                            .with_opacity(0.0)
                            .with_motion(still(LayerMotion::Glide(LEAVE))),
                    );
                }
            }
        }

        // One pulse per slot in attention, played once per transition.
        let mut attention = Vec::new();
        let elements: Vec<PlacedElement> = self.window_elements().copied().collect();
        for element in &elements {
            let key = element.path.item;
            let wants = if key == OVERFLOW_KEY {
                let shown: Vec<u64> = self
                    .window_elements()
                    .map(|placed| placed.path.item)
                    .collect();
                self.window_list
                    .shown()
                    .slots
                    .iter()
                    .any(|slot| slot.attention && !shown.contains(&slot.key))
            } else {
                self.window_list
                    .slot(key)
                    .is_some_and(|slot| slot.attention)
                    && !self.window_list.is_placeholder(key)
            };
            // Quiet mode and Focus keep the plate still.
            if !wants || !look.attention.pulse() {
                continue;
            }
            let container = self.layout.containers[element.container].kind;
            let shape = plate_shape(element, container, &look);
            let generation = pulse_generation(
                &self.list_layers.attention,
                key,
                &mut self.list_layers.next_generation,
            );
            attention.push((key, generation, shape));
        }
        for (slot, generation, shape) in &attention {
            let fresh = !self
                .list_layers
                .attention
                .iter()
                .any(|(seen, seen_generation, _)| seen == slot && seen_generation == generation);
            let key = pulse_key(*slot);
            let spec = match shape {
                Shape::RoundedRect { bounds, radius } => {
                    LayerSpec::solid(key, palette.accent, *bounds, *radius)
                }
                other => LayerSpec::painted(key, other.bounds(), fresh),
            };
            layers.push(spec.with_opacity(0.0).with_motion(LayerMotion::Pulse {
                peak: PULSE_PEAK,
                cycles: PULSE_CYCLES,
                period: PULSE_PERIOD,
                generation: *generation,
            }));
        }
        self.list_layers.attention = attention;
        layers
    }

    /// Paint one of the list's painted layers, when `key` names one.
    pub(super) fn paint_list_layer(
        &self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        if key == ACTIVE_PAINTED_KEY {
            if let Some(rect) = self.list_layers.last_active {
                let length = rect.width().max(rect.height());
                let bar = Shape::Hexagon {
                    bounds: rect,
                    point_depth: (length / 4.0).min(1.5),
                    axis: if self.spec.edge.is_horizontal() {
                        ShapeAxis::Horizontal
                    } else {
                        ShapeAxis::Vertical
                    },
                };
                context.fill_shape(&bar, Fill::Solid(palette.active_line))?;
            }
            return Ok(());
        }
        let pulsing = self
            .list_layers
            .attention
            .iter()
            .find(|(slot, ..)| pulse_key(*slot) == key);
        if let Some((_, _, shape)) = pulsing {
            context.fill_shape(shape, Fill::Solid(palette.accent))?;
        }
        Ok(())
    }
}

/// The pulse layer key of a slot: stable for as long as the slot lives.
fn pulse_key(slot: u64) -> LayerKey {
    LayerKey(((slot ^ (slot >> 32)) as u32) | PULSE_KEY_BIT)
}

/// The generation the pulse of the slot `key` plays under: the one it already
/// has while it stays in attention, so its pulse never replays, else a fresh
/// one drawn from `next`.
fn pulse_generation(attention: &[(u64, u64, Shape)], key: u64, next: &mut u64) -> u64 {
    match attention.iter().find(|(seen, ..)| *seen == key) {
        Some((_, generation, _)) => *generation,
        None => {
            *next += 1;
            *next
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::pulse_generation;
    use crate::config::WindowButtons;
    use crate::render::theme::Palette;
    use crate::render::{DpiScale, LogicalRect, Shape};
    use crate::ui::bar::window_list::{LaneState, ProgressShown, SlotBadge, WindowSlot};
    use crate::ui::bar::window_list_pointer_tests::{laid_out_bar, slot, view};

    #[test]
    fn the_active_line_stands_down_on_a_button_whose_lane_shows_progress() {
        let busy = SlotBadge { overlay: None, progress: Some(ProgressShown { state: LaneState::Normal, value: Some(9) }) };
        let mut bar = laid_out_bar(2);
        let scale = DpiScale::from_dots_per_inch(96);
        let mut active_line = |first: WindowSlot, second: WindowSlot| {
            bar.set_window_list(view(vec![first, second], WindowButtons::Icons));
            bar.list_scene(&Palette::CORRIDOR, scale);
            bar.list_layers.active
        };
        let active = |key: u64| WindowSlot { active: true, ..slot(key, "a") };
        assert!(active_line(active(1), slot(2, "b")).is_some());
        assert_eq!(active_line(WindowSlot { badge: busy, ..active(1) }, slot(2, "b")), None);
        assert!(active_line(WindowSlot { badge: busy, ..slot(1, "a") }, active(2)).is_some(), "another button's lane");
    }

    #[test]
    fn a_slot_staying_in_attention_keeps_its_pulse_and_a_new_one_gets_its_own() {
        let plate = Shape::RoundedRect {
            bounds: LogicalRect {
                left: 0.0,
                top: 0.0,
                right: 10.0,
                bottom: 10.0,
            },
            radius: 2.0,
        };
        let attention = [(4, 7, plate)];
        let mut next = 7;
        assert_eq!(pulse_generation(&attention, 4, &mut next), 7);
        assert_eq!(next, 7);
        assert_eq!(pulse_generation(&attention, 5, &mut next), 8);
        assert_eq!(pulse_generation(&attention, 6, &mut next), 9);
    }
}
