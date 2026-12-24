//! While a hive's card is up, a line under each of its members' buttons: one
//! device pixel in the secondary text, one DIP in from the plate's far edge
//! and eight short of each end, a solid layer per button that fades in with
//! the card and out after it. A member inside the overflow tile marks the
//! tile, once. Information only: nothing here answers the pointer.

// -- Crate Imports --
use super::Bar;
use super::layout::BarLayout;
use crate::config::DockEdge;
use crate::render::theme::Palette;
use crate::render::{DpiScale, Easing, LayerKey, LayerMotion, LayerSpec, LogicalPoint, LogicalRect, Timing};

/// Underline layers take keys with this bit set and the top bit clear, one
/// per button, from its key.
const UNDERLINE_KEY_BIT: u32 = 0x4000_0000;
const ARRIVE: Timing = Timing::new(83, Easing::Linear);
const LEAVE: Timing = Timing::new(150, Easing::Linear);
/// How far in from the plate's far edge the line runs, and how short of
/// each end it stops.
const EDGE_INSET: f32 = 1.0;
const END_INSET: f32 = 8.0;

/// What the underlines show: the members' buttons by key, and the lines the
/// last scene drew, which a leaving line fades out over.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct MemberUnderline {
    slots: Vec<u64>,
    shown: Vec<(u64, LogicalRect)>,
    /// Where they rest, the bar at rest.
    rested: Vec<(u64, LogicalRect)>,
}

impl Bar {
    /// Underline the buttons holding `slots`, a hive's members, or none.
    /// Returns whether that changes what shows.
    pub fn set_member_underline(&mut self, slots: Vec<u64>) -> bool {
        let changed = self.underline.slots != slots;
        self.underline.slots = slots;
        changed
    }

    /// The underline layers for this frame.
    pub(super) fn underline_scene(&mut self, palette: &Palette, scale: DpiScale) -> Vec<LayerSpec> {
        let lines_on = |layout: &BarLayout| {
            let mut lines: Vec<(u64, LogicalRect)> = Vec::new();
            for element in self.underline.slots.iter().filter_map(|slot| Bar::button_of(layout, *slot)) {
                let key = element.path.item;
                if !lines.iter().any(|(seen, _)| *seen == key) {
                    lines.push((key, underline_rect(element.visual, self.spec.edge, scale)));
                }
            }
            lines
        };
        let (rested, lines) = (lines_on(&self.layout), lines_on(self.shown()));
        let arrive = LayerMotion::From {
            opacity: 0.0,
            offset: LogicalPoint { x: 0.0, y: 0.0 },
            timing: ARRIVE,
        };
        let mut layers: Vec<LayerSpec> = Vec::new();
        for ((key, rect), rest) in lines.iter().zip(&rested) {
            let fresh = !self.underline.rested.contains(rest);
            let motion = if fresh { arrive } else { LayerMotion::None };
            layers.push(LayerSpec::solid(underline_key(*key), palette.text_secondary, *rect, 0.0).with_motion(motion));
        }
        for (key, rect) in &self.underline.shown {
            if !lines.iter().any(|(kept, _)| kept == key) {
                let leaving = LayerSpec::solid(underline_key(*key), palette.text_secondary, *rect, 0.0);
                layers.push(leaving.with_opacity(0.0).with_motion(LayerMotion::Glide(LEAVE)));
            }
        }
        self.underline.shown = lines;
        self.underline.rested = rested;
        layers
    }
}

/// The underline layer key of a button: stable for as long as it lives.
fn underline_key(slot: u64) -> LayerKey {
    LayerKey((((slot ^ (slot >> 32)) as u32) & !(UNDERLINE_KEY_BIT << 1)) | UNDERLINE_KEY_BIT)
}

/// The line under a member's plate: one device pixel, inset from the far
/// edge and short of both ends.
fn underline_rect(plate: LogicalRect, edge: DockEdge, scale: DpiScale) -> LogicalRect {
    let pixel = scale.device_pixel();
    match edge {
        DockEdge::Bottom => LogicalRect {
            left: plate.left + END_INSET,
            right: plate.right - END_INSET,
            top: plate.top + EDGE_INSET,
            bottom: plate.top + EDGE_INSET + pixel,
        },
        DockEdge::Top => LogicalRect {
            left: plate.left + END_INSET,
            right: plate.right - END_INSET,
            top: plate.bottom - EDGE_INSET - pixel,
            bottom: plate.bottom - EDGE_INSET,
        },
        DockEdge::Left => LogicalRect {
            left: plate.right - EDGE_INSET - pixel,
            right: plate.right - EDGE_INSET,
            top: plate.top + END_INSET,
            bottom: plate.bottom - END_INSET,
        },
        DockEdge::Right => LogicalRect {
            left: plate.left + EDGE_INSET,
            right: plate.left + EDGE_INSET + pixel,
            top: plate.top + END_INSET,
            bottom: plate.bottom - END_INSET,
        },
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{UNDERLINE_KEY_BIT, underline_key, underline_rect};
    use crate::config::DockEdge;
    use crate::render::{DpiScale, LogicalRect};

    #[test]
    fn the_line_sits_by_the_far_edge_short_of_each_end_and_its_key_is_its_own() {
        let plate = LogicalRect {
            left: 100.0,
            top: 8.0,
            right: 148.0,
            bottom: 48.0,
        };
        let line = underline_rect(plate, DockEdge::Bottom, DpiScale::from_dots_per_inch(96));
        assert_eq!((line.left, line.right, line.top), (108.0, 140.0, 9.0));
        assert_eq!(line.bottom - line.top, 1.0);
        let key = underline_key(u64::MAX).0;
        assert_eq!(key & 0x8000_0000, 0, "never a pulse's key");
        assert_ne!(key & UNDERLINE_KEY_BIT, 0);
    }
}
