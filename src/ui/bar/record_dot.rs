//! The red dot on the bar while a recording runs: a cell opening the status
//! side, before telemetry and the clock, on every bar whatever its lineup.
//! A click stops the recording, keeping its file, and its tip says so. The
//! dot is 10 DIP in the critical colour, round on premium and a hexagon on
//! console, as the recording's other dots. It is a compositor layer above the
//! frame rather than part of it, so it breathes with no repaint: down to 55
//! percent and back every 1.6 s, a faint halo swelling and fading under it
//! twice a breath. At reduced motion and with animations off it holds still
//! at full strength, with no halo.

// -- Std Imports --
use std::cell::Cell;
use std::time::Duration;

// -- Crate Imports --
use super::Bar;
use super::layout::{BarLayout, PlacedElement, WidgetPath, Zone};
use super::spec::{ModuleKind, WidgetFrame};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, LayerKey, LayerMotion, LayerSpec, MotionScale, RenderContext};
use crate::ui::controls::centred_box;
use crate::ui::instruments::record_parts::{RECORD_DOT, draw_dot};
use crate::ui::widget::{Widget, WidgetAction};

const HALO_KEY: LayerKey = LayerKey(26);
const DOT_KEY: LayerKey = LayerKey(27);
/// The dot's breath: the strength it falls to, and how long one takes.
pub(super) const DOT_LOW: f32 = 0.55;
pub(super) const BREATH: Duration = Duration::from_millis(1600);
/// The halo: its side, the strength it swells to, and its period, two to a
/// breath.
pub(super) const HALO: f32 = 14.0;
pub(super) const HALO_PEAK: f32 = 0.25;
pub(super) const HALO_PERIOD: Duration = Duration::from_millis(800);
/// Breaths enough to outlast any recording.
const ENDLESS: u32 = u32::MAX;
/// The room a layer keeps around its shape for the edge's smoothing.
const LAYER_MARGIN: f32 = 1.0;

/// The red dot's state on one bar.
#[derive(Default)]
pub(super) struct RecordDot {
    /// The dot's run while a recording shows it: a new run breathes anew.
    run: Option<u64>,
    runs: u64,
    /// Motion is reduced or off: the dot holds still.
    still: Cell<bool>,
    /// The colour and style its layers were last painted in.
    painted: Cell<Option<(Color, BarStyle)>>,
}

impl RecordDot {
    pub(super) fn shows(&self) -> bool {
        self.run.is_some()
    }

    /// Follow the motion the bars play with: only full motion breathes.
    pub(super) fn follow_motion(&self, motion: MotionScale) {
        self.still.set(motion != MotionScale::Full);
    }
}

/// The dot's cell. It draws nothing in the frame: the dot is a layer.
pub(super) struct RecordDotCell;

impl Widget for RecordDotCell {
    fn is_interactive(&self) -> bool {
        true
    }

    fn draw(&self, _context: &mut RenderContext<'_>, _frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        Ok(())
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::StopRecording
    }
}

impl Bar {
    /// Whether a recording shows its red dot; the bar lays itself out again
    /// at once. Reports whether that changed.
    pub fn set_recording(&mut self, recording: bool) -> bool {
        let dot = &mut self.status.record_dot;
        if dot.shows() == recording {
            return false;
        }
        dot.runs += 1;
        dot.run = recording.then_some(dot.runs);
        // The End zone's elements move along by one: a hover or a press on
        // one of them would name its neighbour.
        let kept = |path: Option<WidgetPath>| path.filter(|path| path.zone != Zone::End);
        self.interaction.hovered = kept(self.interaction.hovered);
        self.interaction.pressed = kept(self.interaction.pressed);
        let spec = self.spec;
        self.rebuild_zones(&spec);
        self.layout = BarLayout::default();
        true
    }

    /// The dot's cell in the last frame, while it shows.
    fn dot_element(&self) -> Option<&PlacedElement> {
        self.status.record_dot.run?;
        self.layout.elements.iter().find(|element| element.kind == ModuleKind::RecordingDot)
    }

    /// The dot's layers for this frame: the halo under the dot while it
    /// breathes, the dot alone while it holds still.
    pub(super) fn dot_scene(&self, palette: &Palette) -> Vec<LayerSpec> {
        let dot = &self.status.record_dot;
        let (Some(run), Some(element)) = (dot.run, self.dot_element()) else {
            return Vec::new();
        };
        let dirty = dot.painted.get() != Some((palette.status_critical, self.spec.aesthetic));
        let layer = |key, side: f32| LayerSpec::painted(key, centred_box(element.visual, side + LAYER_MARGIN * 2.0), dirty);
        let breath = |peak, period| LayerMotion::Pulse { peak, cycles: ENDLESS, period, generation: run };
        if dot.still.get() {
            return vec![layer(DOT_KEY, RECORD_DOT)];
        }
        vec![
            layer(HALO_KEY, HALO).with_opacity(0.0).with_motion(breath(HALO_PEAK, HALO_PERIOD)),
            layer(DOT_KEY, RECORD_DOT).with_motion(breath(DOT_LOW, BREATH)),
        ]
    }

    /// Paint the dot's layer `key`, when it names one.
    pub(super) fn paint_dot_layer(
        &self,
        key: LayerKey,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<bool, RenderError> {
        let side = match key {
            DOT_KEY => RECORD_DOT,
            HALO_KEY => HALO,
            _ => return Ok(false),
        };
        if let Some(element) = self.dot_element() {
            let style = self.spec.aesthetic;
            draw_dot(context, style, (element.visual, side), palette.status_critical)?;
            self.status.record_dot.painted.set(Some((palette.status_critical, style)));
        }
        Ok(true)
    }
}
