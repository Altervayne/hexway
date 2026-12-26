//! The window list's compositor layers, above the hover veil: the active line,
//! which glides 150 ms between buttons on rounded plates and fades in place as
//! a hex-bar on console bars and stands down on a button whose lane shows its
//! app's progress, and the breath of each call whose plate shows: three
//! breaths once per call, in the plate's colour, resting invisible, played
//! only while nothing calms the bar. Nothing moves at rest.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::Bar;
use super::call_breaths::{BREATH_CYCLES, BREATH_FADE, BREATH_PERIOD, Breath, breath_step, still_due};
use super::dock::front_line_rect;
use super::layout::BarLayout;
use super::plates::plate_shape;
use super::spec::BarLook;
use super::window_list::{CallShown, OVERFLOW_KEY, active_line_rect, slot_call, worst_call};
use crate::config::Detail;
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, Easing, Error as RenderError, Fill, LayerKey, LayerMotion, LayerSpec, LogicalPoint,
    LogicalRect, RenderContext, Shape, ShapeAxis, Timing,
};

const ACTIVE_SOLID_KEY: LayerKey = LayerKey(30);
const ACTIVE_PAINTED_KEY: LayerKey = LayerKey(31);
/// Breath layers take keys with this bit set, one per button or row, from
/// its key.
const PULSE_KEY_BIT: u32 = 0x8000_0000;

const ARRIVE: Timing = Timing::new(83, Easing::Linear);
const GLIDE: Timing = Timing::new(150, Easing::Decelerate);
const LEAVE: Timing = Timing::new(150, Easing::Linear);
/// The active line's corners, on the dock's thicker line, square on
/// console, and on every other.
const DOCK_LINE_RADIUS: f32 = 2.0;
const LINE_RADIUS: f32 = 1.5;

/// What the list's layers showed last.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ListLayers {
    /// Where the active line rests, the bar at rest.
    active: Option<LogicalRect>,
    last_active: Option<LogicalRect>,
    /// The breaths playing.
    breaths: Vec<Breath>,
    /// The breaths handed to buttons and rows since the last frame, by key,
    /// and whether the last view handed any.
    pub(super) handed: Vec<(u64, u64, Instant)>,
    pub(super) called: bool,
}

impl Bar {
    /// Whether this bar draws its marks as hex-bars; the dock has marks of its
    /// own.
    fn hex_bars(&self) -> bool {
        !self.spec.is_dock() && (self.spec.is_console() || self.spec.details.contains(Detail::HexBars))
    }

    /// The list's layers for this frame.
    pub(super) fn list_scene(&mut self, palette: &Palette, scale: DpiScale) -> Vec<LayerSpec> {
        self.list_scene_at(palette, scale, Instant::now())
    }

    /// The list's layers for a frame drawn at `now`.
    fn list_scene_at(&mut self, palette: &Palette, scale: DpiScale, now: Instant) -> Vec<LayerSpec> {
        let look = BarLook {
            palette,
            spec: &self.spec,
            catalog: self.catalog,
            floating: self.floating,
            attention: self.status.attention,
            badges: self.badge_look(),
            glass: self.glass.as_deref(),
            ground_lent: self.ground_lent,
        };
        let mut layers = Vec::new();

        // The active line: on the active slot's button, or on the overflow
        // tile when that slot is inside it. It stands down on a button whose
        // lane shows the app's progress.
        let line = |layout: &BarLayout| {
            let slot = self.window_list.shown().slots.iter().find(|slot| slot.active)?;
            let element = Bar::button_of(layout, slot.key)?;
            let lane_shown = element.path.item == slot.key && slot.badge.progress.is_some();
            (!lane_shown).then(|| match self.spec.is_dock() {
                true => front_line_rect(element.visual, scale),
                false => active_line_rect(element.visual, self.spec.edge, scale),
            })
        };
        // It glides when it changes places at rest, and otherwise stays with its
        // button as the dock grows.
        let (target, drawn) = (line(&self.layout), line(self.shown()));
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
        let radius = match (self.spec.is_dock(), self.spec.is_console()) {
            (true, true) => 0.0,
            (true, false) => DOCK_LINE_RADIUS,
            (false, _) => LINE_RADIUS,
        };
        match (drawn, hex_bars) {
            (Some(rect), false) => {
                let motion = still(if previous.is_some() {
                    LayerMotion::Glide(GLIDE)
                } else {
                    arrive
                });
                layers.push(
                    LayerSpec::solid(ACTIVE_SOLID_KEY, palette.active_line, rect, radius)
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
                        LayerSpec::solid(ACTIVE_SOLID_KEY, palette.active_line, last, radius)
                    };
                    layers.push(
                        leaving
                            .with_opacity(0.0)
                            .with_motion(still(LayerMotion::Glide(LEAVE))),
                    );
                }
            }
        }

        // One breath per button or row whose call's plate shows, played
        // once per call; a calm drops what was handed meanwhile.
        let handed = still_due(std::mem::take(&mut self.list_layers.handed), now);
        let mut breaths = Vec::new();
        let elements = self.window_elements().zip(self.shown_window_elements());
        for (element, shown) in elements.filter(|_| look.attention.pulse()) {
            let key = element.path.item;
            let Some((call, handed)) = self.element_call(key, &handed) else {
                continue;
            };
            let playing = self.list_layers.breaths.iter().find(|breath| breath.key == key);
            let plate = |element| plate_shape(element, self.layout.containers[element.container].kind, &look);
            let step = breath_step(playing, handed, (key, plate(element), call.kind), now);
            // A breath under way stays with its plate as the dock grows.
            breaths.extend(step.map(|breath| if breath.fading.is_some() { breath } else { Breath { drawn: plate(shown), ..breath } }));
        }
        for breath in &breaths {
            let fresh = !self.list_layers.breaths.contains(breath);
            let key = pulse_key(breath.key);
            let spec = match breath.drawn {
                Shape::RoundedRect { bounds, radius } => LayerSpec::solid(key, look.breath_colour(breath.kind), bounds, radius),
                other => LayerSpec::painted(key, other.bounds(), fresh),
            };
            let motion = match breath.fading {
                Some((_, opacity)) => LayerMotion::From { opacity, offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: BREATH_FADE },
                None => LayerMotion::Pulse {
                    peak: look.breath_peak(breath.kind),
                    cycles: BREATH_CYCLES,
                    period: BREATH_PERIOD,
                    generation: breath.generation,
                },
            };
            layers.push(spec.with_opacity(0.0).with_motion(motion));
        }
        self.list_layers.breaths = breaths;
        layers
    }

    /// How long until the breath that ends first is over, so the bar draws
    /// again then and lets it go; `None` while none plays.
    pub fn breath_left(&self, now: Instant) -> Option<Duration> {
        self.list_layers.breaths.iter().map(|breath| breath.ends().saturating_duration_since(now)).min()
    }

    /// Whether the view the bar took last handed it a breath: a new call.
    pub fn newly_called(&self) -> bool {
        self.list_layers.called
    }

    /// The call whose plate the button or row `key` shows, and the breath
    /// handed to it: the overflow tile's is the first among the slots inside
    /// it, with the newest breath handed to any of them.
    pub(super) fn element_call(&self, key: u64, handed: &[(u64, u64)]) -> Option<(CallShown, Option<u64>)> {
        let handed_to = |key: u64| handed.iter().filter(|(to, _)| *to == key).map(|(_, generation)| *generation).max();
        if key == OVERFLOW_KEY {
            let inside = self.overflow_slots();
            let slots = self.window_list.shown().slots.iter().filter(|slot| inside.contains(&slot.key));
            let call = worst_call(slots.map(|slot| slot.badge.call))?;
            return Some((call, inside.into_iter().filter_map(handed_to).max()));
        }
        if self.window_list.is_placeholder(key) {
            return None;
        }
        let call = match self.window_list.child(key) {
            Some((_, child)) => child.badge.call,
            None => slot_call(self.window_list.slot(key)?, self.spec.is_wide()),
        }?;
        Some((call, handed_to(key)))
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
        let breathing = self.list_layers.breaths.iter().find(|breath| pulse_key(breath.key) == key);
        if let Some(breath) = breathing {
            context.fill_shape(&breath.drawn, Fill::Solid(self.look(palette).breath_colour(breath.kind)))?;
        }
        Ok(())
    }
}

/// The breath layer key of a button or row: stable for as long as it lives.
fn pulse_key(key: u64) -> LayerKey {
    LayerKey(((key ^ (key >> 32)) as u32) | PULSE_KEY_BIT)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OVERFLOW_KEY, pulse_key};
    use crate::config::WindowButtons;
    use crate::render::theme::Palette;
    use crate::render::{Color, DpiScale, LayerKey, LayerMotion, LayerSpec};
    use std::time::{Duration, Instant};
    use crate::ui::bar::Bar;
    use crate::ui::bar::layout_tests::{bar_size, every_spec};
    use crate::ui::bar::spec::BarSpec;
    use crate::ui::bar::window_list::{CallKind, CallShown, LaneState, ProgressShown, SlotBadge, WindowChild, WindowSlot};
    use crate::ui::bar::window_list_pointer_tests::{laid_out_bar, slot, view};
    use crate::ui::status::AttentionShown;

    /// Each breath in `layers`: its key, its generation, its peak and its
    /// solid fill, when it is one.
    fn breaths(layers: &[LayerSpec]) -> Vec<(LayerKey, u64, f32, Option<Color>)> {
        layers
            .iter()
            .filter_map(|layer| match layer.motion {
                LayerMotion::Pulse { generation, peak, .. } => Some((layer.key, generation, peak, solid_fill(layer))),
                _ => None,
            })
            .collect()
    }

    /// The colour a solid layer fills with, among the call colours.
    fn solid_fill(layer: &LayerSpec) -> Option<Color> {
        let palette = Palette::CORRIDOR;
        [palette.status_critical, palette.status_paused, palette.accent]
            .into_iter()
            .find(|color| layer.content == LayerSpec::solid(layer.key, *color, layer.bounds, 0.0).content)
    }

    fn calling(key: u64, kind: CallKind, breath: Option<u64>) -> WindowSlot {
        WindowSlot { badge: SlotBadge { call: Some(CallShown { kind, breath }), ..SlotBadge::default() }, ..slot(key, "a") }
    }

    fn scene(bar: &mut Bar) -> Vec<(LayerKey, u64, f32, Option<Color>)> {
        breaths(&bar.list_scene(&Palette::CORRIDOR, DpiScale::from_dots_per_inch(96)))
    }

    #[test]
    fn the_active_line_stands_down_on_a_button_whose_lane_shows_progress() {
        let busy = SlotBadge { progress: Some(ProgressShown { state: LaneState::Normal, value: Some(9) }), ..SlotBadge::default() };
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
    fn a_handed_breath_plays_once_in_its_call_s_colour_at_its_peak_and_goes_on_while_it_plays() {
        let mut bar = laid_out_bar(3);
        assert!(!bar.spec.is_console(), "rounded plates breathe as solid layers");
        let palette = Palette::CORRIDOR;
        let slots = |breaths: [Option<u64>; 3]| {
            let kinds = [CallKind::Error, CallKind::Paused, CallKind::Attention];
            view((0..3).map(|index| calling(index as u64 + 1, kinds[index], breaths[index])).collect(), WindowButtons::Icons)
        };
        assert!(bar.set_window_list(slots([Some(5), Some(6), Some(7)])));
        let played = scene(&mut bar);
        assert_eq!(
            played,
            [
                (pulse_key(1), 5, 0.12, Some(palette.status_critical)),
                (pulse_key(2), 6, 0.08, Some(palette.status_paused)),
                (pulse_key(3), 7, 0.12, Some(palette.accent)),
            ]
        );
        assert_eq!(scene(&mut bar), played, "the next frame plays the same breaths on");
        bar.set_window_list(slots([None, None, None]));
        assert_eq!(scene(&mut bar), played, "the next view holds the plates still and the breaths play on");
        assert!(bar.window_list.shown().slots.iter().all(|slot| slot.badge.call.is_some_and(|call| call.breath.is_none())));
    }

    #[test]
    fn a_breath_alone_repaints_and_the_view_keeps_none() {
        let mut bar = laid_out_bar(2);
        let still = || view(vec![calling(1, CallKind::Error, None), slot(2, "b")], WindowButtons::Icons);
        assert!(bar.set_window_list(still()));
        assert!(!bar.set_window_list(still()), "nothing changed");
        assert!(bar.set_window_list(view(vec![calling(1, CallKind::Error, Some(3)), slot(2, "b")], WindowButtons::Icons)));
        assert_eq!(bar.window_list.shown().slots[0], calling(1, CallKind::Error, None));
    }

    #[test]
    fn only_a_view_handing_a_breath_calls_newly_so_a_replayed_call_reveals_nothing() {
        let mut bar = laid_out_bar(2);
        bar.set_window_list(view(vec![calling(1, CallKind::Error, None), slot(2, "b")], WindowButtons::Icons));
        assert!(!bar.newly_called(), "sent again after a restart: a still plate");
        bar.set_window_list(view(vec![calling(1, CallKind::Error, Some(3)), slot(2, "b")], WindowButtons::Icons));
        assert!(bar.newly_called());
        bar.set_window_list(view(vec![calling(1, CallKind::Error, None), slot(2, "b")], WindowButtons::Icons));
        assert!(!bar.newly_called(), "the same call on the next list");
    }

    #[test]
    fn a_bar_given_a_button_without_its_breath_holds_its_plate_still() {
        let mut bar = laid_out_bar(2);
        bar.set_window_list(view(vec![calling(1, CallKind::Error, None), calling(2, CallKind::Attention, None)], WindowButtons::Icons));
        assert_eq!(scene(&mut bar), [], "the breath went to the bar the button came from");
    }

    #[test]
    fn a_calm_drops_a_breath_handed_meanwhile_and_its_end_plays_none() {
        for calm in [AttentionShown::Still, AttentionShown::PipOnly] {
            let mut bar = laid_out_bar(2);
            bar.set_attention(calm);
            bar.set_window_list(view(vec![calling(1, CallKind::Error, Some(4)), slot(2, "b")], WindowButtons::Icons));
            assert_eq!(scene(&mut bar), [], "{calm:?}");
            bar.set_attention(AttentionShown::Full);
            assert_eq!(scene(&mut bar), [], "{calm:?}: never played after");
        }
    }

    #[test]
    fn the_overflow_tile_breathes_for_a_call_inside_it() {
        let mut bar = laid_out_bar(80);
        let slots: Vec<WindowSlot> = (1..=80).map(|key| slot(key, "a")).collect();
        bar.set_window_list(view(slots.clone(), WindowButtons::Icons));
        let hidden = *bar.overflow_slots().first().expect("the list overflows");
        let mut calls = slots;
        calls[hidden as usize - 1] = calling(hidden, CallKind::Paused, Some(9));
        bar.set_window_list(view(calls, WindowButtons::Icons));
        let played = scene(&mut bar);
        assert_eq!(played.iter().map(|(key, generation, ..)| (*key, *generation)).collect::<Vec<_>>(), [(pulse_key(OVERFLOW_KEY), 9)]);
    }

    #[test]
    fn on_a_wide_bar_the_paused_window_s_row_breathes_and_its_app_row_under_an_error_lane_does_not() {
        let wide: BarSpec = every_spec().into_iter().find(BarSpec::is_wide).expect("a wide spec");
        let size = bar_size(&wide, 1920.0, 1080.0);
        let mut bar = Bar::new(wide, crate::locale::Catalog::english());
        let lane = |state| Some(ProgressShown { state, value: Some(9) });
        let failed_seen = SlotBadge { progress: lane(LaneState::Error), ..SlotBadge::default() };
        let paused = SlotBadge { progress: lane(LaneState::Paused), call: Some(CallShown { kind: CallKind::Paused, breath: Some(4) }), ..SlotBadge::default() };
        let row = |key: u64, badge: SlotBadge| WindowChild { key, window: Some(key as isize), title: "a".to_owned(), active: false, member: None, badge, hung: false };
        let app = WindowSlot { windows: 2, badge: failed_seen, children: vec![row(10, failed_seen), row(11, paused)], ..slot(1, "Code") };
        bar.set_window_list(view(vec![app], WindowButtons::Icons));
        bar.layout = crate::ui::bar::layout::lay_out(
            &wide,
            size,
            &bar.modules_for(crate::ui::bar::layout::Zone::Start),
            &bar.modules_for(crate::ui::bar::layout::Zone::End),
            &bar.window_list_input(),
        );
        let played = scene(&mut bar);
        assert_eq!(played.iter().map(|(key, generation, ..)| (*key, *generation)).collect::<Vec<_>>(), [(pulse_key(11), 4)]);
        assert_eq!(played[0].2, 0.08, "a pause's peak");
    }

    #[test]
    fn a_breath_never_plays_past_its_cycles_and_fades_when_its_plate_changes() {
        let mut bar = laid_out_bar(2);
        let palette = Palette::CORRIDOR;
        let scale = DpiScale::from_dots_per_inch(96);
        let start = Instant::now();
        let at = |bar: &mut Bar, after: u64| bar.list_scene_at(&palette, scale, start + Duration::from_millis(after));
        bar.set_window_list(view(vec![calling(1, CallKind::Error, Some(5)), slot(2, "b")], WindowButtons::Icons));
        assert_eq!(breaths(&at(&mut bar, 0)).len(), 1);
        assert_eq!(bar.breath_left(start), Some(Duration::from_millis(2700)), "the bar draws again when it ends");
        bar.set_window_list(view(vec![calling(1, CallKind::Attention, None), slot(2, "b")], WindowButtons::Icons));
        let faded = at(&mut bar, 225);
        assert!(breaths(&faded).is_empty(), "never played again under its new colour");
        let fade = faded.iter().find(|layer| layer.key == pulse_key(1)).expect("the breath fades out");
        assert!(matches!(fade.motion, LayerMotion::From { opacity, .. } if opacity > 0.08), "{:?}", fade.motion);
        assert_eq!(fade.opacity, 0.0);
        assert_eq!(solid_fill(fade), Some(palette.status_critical), "in the colour it breathed in");
        assert_eq!(bar.breath_left(start + Duration::from_millis(225)), Some(Duration::from_millis(150)));
        assert!(at(&mut bar, 300).iter().any(|layer| layer.key == pulse_key(1)), "the fade runs on");
        assert!(!at(&mut bar, 375).iter().any(|layer| layer.key == pulse_key(1)), "then it goes");
        assert_eq!(bar.breath_left(start + Duration::from_millis(375)), None);

        let mut still = laid_out_bar(2);
        still.set_window_list(view(vec![calling(1, CallKind::Error, Some(6)), slot(2, "b")], WindowButtons::Icons));
        at(&mut still, 0);
        assert_eq!(breaths(&at(&mut still, 2699)).len(), 1);
        assert!(!at(&mut still, 2700).iter().any(|layer| layer.key == pulse_key(1)), "dropped at its end: never a fourth cycle");
    }
}
