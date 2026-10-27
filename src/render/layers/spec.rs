//! The layer scene a window asks for: a declarative list, rebuilt by `ui` for
//! every frame and realized by `render` as composition visuals above the
//! window's base content. `ui` never holds a composition object; it says what
//! each layer is and how a change to it should arrive, and how it leaves. A
//! layer whose spec did not change is left alone, so describing the same
//! scene again moves nothing.

// -- Crate Imports --
use super::motion::Timing;
use super::reveal::RevealEdge;
use crate::render::color::Color;
use crate::render::geometry::{LogicalPoint, LogicalRect};

/// A layer's identity across frames. `ui` names its roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LayerKey(pub u32);

/// What a layer shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LayerContent {
    /// A flat colour, stretched by the compositor at no cost per pixel. Only
    /// a solid layer may change size in motion: it holds no text.
    Solid(Color),
    /// Content `ui` paints, in window coordinates, into the layer's own
    /// surface. Painted layers fade and slide; they never scale, so text never
    /// smears.
    Painted,
}

/// How this frame's change to a layer arrives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LayerMotion {
    /// At once.
    None,
    /// From an opacity and an offset from the resting place, to rest.
    From {
        opacity: f32,
        offset: LogicalPoint,
        timing: Timing,
    },
    /// From wherever the layer is now (its place, size and opacity) to rest.
    /// For a solid layer moving between neighbours.
    Glide(Timing),
    /// Rising from its bottom edge to its full height, once, at its resting
    /// opacity. Solid only: a fill that shows a dwell's progress.
    Rise(Timing),
    /// Uncovered once, when made, from `from` to the opposite edge over
    /// `timing`, its content held still: a stroke drawn on as a wait runs.
    Reveal { from: RevealEdge, timing: Timing },
    /// Opacity alternates every `half_period`, then holds at 1 from
    /// `steady_after`. A new `generation` restarts it.
    Blink {
        half_period: std::time::Duration,
        steady_after: std::time::Duration,
        generation: u64,
    },
    /// Breathes from its resting opacity up to `peak` and back, `cycles`
    /// times, each `period` long, then rests; once per `generation`.
    Pulse {
        peak: f32,
        cycles: u32,
        period: std::time::Duration,
        generation: u64,
    },
    /// Grows from the leading edge over `grow`, then fades out over `fade`,
    /// once per `generation`. Solid only; the layer rests invisible.
    Sweep {
        grow: Timing,
        fade: Timing,
        generation: u64,
    },
    /// Painted only: shows at its resting opacity once `delay` has passed,
    /// turning about its centre a turn every `period`, `turns` times, then
    /// rests unturned. With animations off it shows after the same delay and
    /// holds still.
    /// Once per `generation`; a layer already turning keeps turning.
    Spin {
        period: std::time::Duration,
        turns: u32,
        delay: std::time::Duration,
        generation: u64,
    },
}

/// One layer as the window wants it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerSpec {
    pub key: LayerKey,
    pub content: LayerContent,
    /// Where it rests, in window DIPs.
    pub bounds: LogicalRect,
    /// The radius of the rounded clip around a solid layer.
    pub corner_radius: f32,
    /// Its resting opacity.
    pub opacity: f32,
    pub motion: LayerMotion,
    /// For a painted layer: paint it this frame.
    pub dirty: bool,
    /// Gone from a later scene, it fades out over this, as it last showed,
    /// before it goes; with none it goes at once.
    pub leave: Option<Timing>,
}

impl LayerSpec {
    /// A solid layer at rest.
    pub fn solid(
        key: LayerKey,
        color: Color,
        bounds: LogicalRect,
        corner_radius: f32,
    ) -> LayerSpec {
        LayerSpec {
            key,
            content: LayerContent::Solid(color),
            bounds,
            corner_radius,
            opacity: 1.0,
            motion: LayerMotion::None,
            dirty: false,
            leave: None,
        }
    }

    /// A painted layer at rest.
    pub fn painted(key: LayerKey, bounds: LogicalRect, dirty: bool) -> LayerSpec {
        LayerSpec {
            key,
            content: LayerContent::Painted,
            bounds,
            corner_radius: 0.0,
            opacity: 1.0,
            motion: LayerMotion::None,
            dirty,
            leave: None,
        }
    }

    pub fn with_opacity(self, opacity: f32) -> LayerSpec {
        LayerSpec { opacity, ..self }
    }

    pub fn with_motion(self, motion: LayerMotion) -> LayerSpec {
        LayerSpec { motion, ..self }
    }

    /// Fading out over `timing` once a scene leaves it out.
    pub fn with_leave(self, timing: Timing) -> LayerSpec {
        LayerSpec { leave: Some(timing), ..self }
    }
}

/// Every layer of a window, bottom to top, above its base content.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerScene {
    pub layers: Vec<LayerSpec>,
}
