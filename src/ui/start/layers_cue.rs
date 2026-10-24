//! The drag's cue as layers above the page: while the pointer holds over a
//! tile's or a group's middle, the merge ring traces itself closed over the
//! hold (four layers, one per side, each the ring uncovered along its band
//! in turn on the compositor, so no frame is drawn as it grows), and a chip
//! under the target says "Hold to group", then "Release to group" once the
//! hold is done. A hold on a tab's pill traces the same ring round the pill
//! over its 400 ms. A hold begun again starts its trace over on the other
//! set of layers. With animations off the ring shows whole at once.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::Start;
use super::drag::{DOT_DWELL, DwellZone, MergeCue};
use super::geometry::PAGE_BLEED;
use super::tab_panel::PILL_HEIGHT;
use crate::config::{BarStyle, StartItem};
use crate::render::{Easing, LayerKey, LayerMotion, LayerSpec, LogicalRect, RevealEdge, Timing};

/// The trace's layers: two sets of four, one per side.
pub(super) const TRACE_KEYS: [[LayerKey; 4]; 2] = [
    [LayerKey(52), LayerKey(53), LayerKey(54), LayerKey(55)],
    [LayerKey(56), LayerKey(57), LayerKey(58), LayerKey(59)],
];
/// The cue's chip.
pub(super) const CUE_KEY: LayerKey = LayerKey(60);

/// How long the hold takes, so the trace closes as it ends.
const HOLD: Duration = Duration::from_millis(500);
/// The ring: 2 DIP of accent, 2 in from the target, its corners 6 round on
/// premium.
pub(super) const RING_INSET: f32 = 2.0;
const RING_RADIUS: f32 = 6.0;
/// The chip: 20 tall, 6 off the target.
pub(super) const CHIP_HEIGHT: f32 = 20.0;
const CHIP_GAP: f32 = 6.0;

/// The ring around a target in `bounds`.
pub(super) fn ring_of(bounds: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: bounds.left + RING_INSET,
        top: bounds.top + RING_INSET,
        right: bounds.right - RING_INSET,
        bottom: bounds.bottom - RING_INSET,
    }
}

/// The ring's corner radius in `style`.
pub(super) fn ring_radius(style: BarStyle) -> f32 {
    match style {
        BarStyle::Premium => RING_RADIUS,
        BarStyle::Console => 0.0,
    }
}

/// The ring round a tab's pill: 2 DIP outside it, its ends round on
/// premium.
pub(super) fn pill_ring(pill: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: pill.left - RING_INSET,
        top: pill.top - RING_INSET,
        right: pill.right + RING_INSET,
        bottom: pill.bottom + RING_INSET,
    }
}

/// The pill ring's corner radius in `style`.
pub(super) fn pill_ring_radius(style: BarStyle) -> f32 {
    match style {
        BarStyle::Premium => PILL_HEIGHT / 2.0 + RING_INSET,
        BarStyle::Console => 0.0,
    }
}

/// A hold whose ring traces itself closed: the ring, its corners, how long
/// the hold takes, and when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Trace {
    pub(super) ring: LogicalRect,
    pub(super) radius: f32,
    hold: Duration,
    began: Instant,
}

/// Each side's band of the ring, the edge its trace starts from, and when
/// it runs: clockwise from the top-left corner, each side in its share of
/// the `hold`.
pub(super) fn trace_sides(ring: LogicalRect, radius: f32, hold: Duration) -> [(LogicalRect, RevealEdge, Timing); 4] {
    let (width, height) = (ring.width(), ring.height());
    let perimeter = (2.0 * (width + height)).max(1.0);
    let share = |length: f32| (hold.as_secs_f32() * 1000.0 * length / perimeter).round() as u64;
    let band = radius + 4.0;
    let outer = |rect: LogicalRect| LogicalRect {
        left: rect.left.max(ring.left - 2.0),
        top: rect.top.max(ring.top - 2.0),
        right: rect.right.min(ring.right + 2.0),
        bottom: rect.bottom.min(ring.bottom + 2.0),
    };
    let edge = LogicalRect {
        left: ring.left - 2.0,
        top: ring.top - 2.0,
        right: ring.right + 2.0,
        bottom: ring.bottom + 2.0,
    };
    let timing = |length: f32, after: f32| Timing::new(share(length), Easing::Linear).after(share(after));
    [
        (outer(LogicalRect { bottom: ring.top + band, ..edge }), RevealEdge::Left, timing(width, 0.0)),
        (outer(LogicalRect { left: ring.right - band, ..edge }), RevealEdge::Top, timing(height, width)),
        (outer(LogicalRect { top: ring.bottom - band, ..edge }), RevealEdge::Right, timing(width, width + height)),
        (outer(LogicalRect { right: ring.left + band, ..edge }), RevealEdge::Bottom, timing(height, 2.0 * width + height)),
    ]
}

/// A two-line cue: its words over a line saying why a drag is refused.
pub(super) const TWO_LINE_CUE: f32 = 38.0;

/// Where a cue under the pointer starts: 28 under it, or over it near the
/// foot of a Start `height` tall.
pub(super) fn cue_top(pointer_y: f32, height: f32) -> f32 {
    let under = pointer_y + 28.0;
    match under + TWO_LINE_CUE > height - 8.0 {
        true => under - 56.0 - TWO_LINE_CUE,
        false => under,
    }
}

/// Where the cue's chip goes for a target in `bounds`: 6 under it, or 6 over
/// it near the grid's foot; `width` wide, centred on it, kept inside Start.
pub(super) fn chip_rect(bounds: LogicalRect, width: f32, body: LogicalRect, start_width: f32) -> LogicalRect {
    let below = bounds.bottom + CHIP_GAP;
    let top = if below + CHIP_HEIGHT <= body.bottom + PAGE_BLEED {
        below
    } else {
        bounds.top - CHIP_GAP - CHIP_HEIGHT
    };
    let center = (bounds.left + bounds.right) / 2.0;
    let left = (center - width / 2.0).round().clamp(8.0, (start_width - 8.0 - width).max(8.0));
    LogicalRect {
        left,
        top,
        right: left + width,
        bottom: top + CHIP_HEIGHT,
    }
}

impl Start {
    /// The merge the drag aims at, and its target's box on the page.
    pub(super) fn merge_target(&self) -> Option<(MergeCue, LogicalRect)> {
        let cue = self.arrange.drag.as_ref()?.merge_cue()?;
        Some((cue, self.spot_place(cue.spot)?))
    }

    /// Whether the merge target is a group, which takes the tile in.
    pub(super) fn merges_into_group(&self, cue: MergeCue) -> bool {
        matches!(self.spot_item(cue.spot), Some(StartItem::Folder { .. }))
    }

    /// The hold under way whose ring traces itself: a merge's round its
    /// target, or a pill's round the pill.
    pub(super) fn trace(&self) -> Option<Trace> {
        let dwell = self.arrange.drag.as_ref()?.dwell?;
        let (ring, radius, hold) = match dwell.zone {
            DwellZone::Merge(_) => {
                let (_, bounds) = self.merge_target().filter(|(cue, _)| !cue.ready)?;
                (ring_of(bounds), ring_radius(self.style), HOLD)
            }
            DwellZone::Pill { panel, tab } => {
                let pill = self.strip_of(panel)?.pill(tab)?;
                (pill_ring(pill), pill_ring_radius(self.style), DOT_DWELL)
            }
            DwellZone::Dot(_) | DwellZone::LeftEdge | DwellZone::RightEdge { .. } => return None,
        };
        Some(Trace {
            ring,
            radius,
            hold,
            began: dwell.started,
        })
    }

    /// The trace's layers and the chip's, above the page.
    pub(super) fn cue_layers(&mut self, layers: &mut Vec<LayerSpec>) {
        if let Some((_, bounds)) = self.merge_target() {
            let body = self.geometry().body;
            let chip_row = chip_rect(bounds, 0.0, body, self.size.width);
            let row = LogicalRect {
                left: 0.0,
                right: self.size.width,
                ..chip_row
            };
            layers.push(LayerSpec::painted(CUE_KEY, row, true));
        } else if let Some(cue) = self.side_cue() {
            let row = LogicalRect {
                left: 0.0,
                top: cue.top,
                right: self.size.width,
                bottom: cue.top + TWO_LINE_CUE,
            };
            layers.push(LayerSpec::painted(CUE_KEY, row, true));
        }
        let Some(trace) = self.trace() else {
            self.motion.trace = None;
            return;
        };
        let set = match self.motion.trace {
            Some((held, set)) if held == trace.began => set,
            Some((_, set)) => !set,
            None => false,
        };
        self.motion.trace = Some((trace.began, set));
        let sides = trace_sides(trace.ring, trace.radius, trace.hold);
        for (key, (band, from, timing)) in TRACE_KEYS[usize::from(set)].iter().zip(sides) {
            let spec = LayerSpec::painted(*key, band, false).with_motion(LayerMotion::Reveal { from, timing });
            layers.push(spec);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{chip_rect, ring_of, trace_sides};
    use crate::render::{LogicalRect, RevealEdge};
    use std::time::Duration;

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
        LogicalRect { left, top, right, bottom }
    }

    #[test]
    fn the_trace_runs_clockwise_and_closes_as_the_hold_ends() {
        let ring = ring_of(rect(16.0, 144.0, 104.0, 232.0));
        let sides = trace_sides(ring, 6.0, Duration::from_millis(500));
        let edges: Vec<RevealEdge> = sides.iter().map(|(_, edge, _)| *edge).collect();
        assert_eq!(edges, [RevealEdge::Left, RevealEdge::Top, RevealEdge::Right, RevealEdge::Bottom]);
        let (_, _, last) = sides[3];
        let ends = last.delay + last.duration;
        assert!(ends.abs_diff(Duration::from_millis(500)) <= Duration::from_millis(2), "{ends:?}");
        assert_eq!(sides[1].2.delay, sides[0].2.duration);
        for (band, _, _) in sides {
            assert!(band.left >= ring.left - 2.0 && band.right <= ring.right + 2.0);
        }
    }

    #[test]
    fn the_chip_sits_under_its_target_or_over_it_at_the_foot() {
        let body = rect(16.0, 144.0, 584.0, 520.0);
        let under = chip_rect(rect(16.0, 144.0, 104.0, 232.0), 100.0, body, 600.0);
        assert_eq!((under.left, under.top), (10.0, 238.0));
        let foot = chip_rect(rect(16.0, 432.0, 104.0, 520.0), 100.0, body, 600.0);
        assert_eq!(foot.bottom, 426.0);
    }
}
