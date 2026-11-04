//! A tool's instrument bar across the frames of one overlay: where its
//! controls sat when last drawn (`BarPlaced`), and the one the pointer is on
//! or pressed. A click completes only on the control it began on. The bar
//! rides a layer above the overlay's base, which fades in with the session's
//! first frame.

// -- Crate Imports --
use crate::render::{LayerKey, LayerMotion, LayerScene, LayerSpec, LogicalPoint, LogicalRect};
use crate::ui::motion::INSTRUMENTS;

/// The room the bar's shadow takes round its plate and hint.
const SHADOW_ROOM: f32 = 12.0;

/// A control the pointer can be on: a part by its place on the bar, and an
/// option of a choice (0 for any other part).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarControl {
    pub(in crate::ui) part: usize,
    pub(in crate::ui) option: usize,
}

/// Where the bar's plate, hint and controls sit, in the overlay's DIPs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct BarPlaced {
    pub(in crate::ui) plate: LogicalRect,
    pub(in crate::ui) hint: LogicalRect,
    pub(super) parts: Vec<LogicalRect>,
    pub(super) controls: Vec<(BarControl, LogicalRect)>,
}

impl BarPlaced {
    /// The control under `point`.
    pub(in crate::ui) fn control_at(&self, point: LogicalPoint) -> Option<BarControl> {
        self.controls.iter().find(|(_, bounds)| bounds.contains(point)).map(|(control, _)| *control)
    }

    /// Everything the bar paints, its shadow included.
    pub(in crate::ui) fn bounds(&self) -> LogicalRect {
        LogicalRect {
            left: self.plate.left.min(self.hint.left) - SHADOW_ROOM,
            top: self.plate.top - SHADOW_ROOM,
            right: self.plate.right.max(self.hint.right) + SHADOW_ROOM,
            bottom: self.hint.bottom + SHADOW_ROOM,
        }
    }
}

#[cfg(test)]
impl BarPlaced {
    /// A bar holding `controls`, its plate round them all.
    pub(in crate::ui) fn with_controls(controls: Vec<(BarControl, LogicalRect)>) -> BarPlaced {
        let plate = controls.iter().fold(LogicalRect::default(), |plate, (_, bounds)| LogicalRect {
            right: plate.right.max(bounds.right),
            bottom: plate.bottom.max(bounds.bottom),
            ..plate
        });
        BarPlaced { plate, controls, ..BarPlaced::default() }
    }
}

/// One overlay's bar.
#[derive(Debug, Default)]
pub struct BarState {
    pub(in crate::ui) placed: Option<BarPlaced>,
    pub(in crate::ui) hovered: Option<BarControl>,
    pub(in crate::ui) pressed: Option<BarControl>,
}

impl BarState {
    /// Whether `point` (overlay DIPs) is on the bar or its hint.
    pub fn on_bar(&self, point: LogicalPoint) -> bool {
        self.placed.as_ref().is_some_and(|placed| placed.plate.contains(point) || placed.hint.contains(point))
    }

    fn control(&self, point: LogicalPoint) -> Option<BarControl> {
        self.placed.as_ref()?.control_at(point)
    }

    /// The pointer is at `point`, or off the overlay: returns whether the
    /// bar draws again.
    pub fn hover(&mut self, point: Option<LogicalPoint>) -> bool {
        let hovered = point.and_then(|point| self.control(point));
        std::mem::replace(&mut self.hovered, hovered) != hovered
    }

    /// A press at `point`: whether the bar takes it, which it then keeps
    /// until the release.
    pub fn press(&mut self, point: LogicalPoint) -> bool {
        self.pressed = self.control(point);
        self.on_bar(point)
    }

    /// Whether the bar holds a press.
    pub fn holds_press(&self) -> bool {
        self.pressed.is_some()
    }

    /// The release ending a press the bar kept: the control a click on it
    /// completed, if it ended where it began.
    pub fn release(&mut self, point: LogicalPoint) -> Option<BarControl> {
        let pressed = self.pressed.take()?;
        (self.control(point) == Some(pressed)).then_some(pressed)
    }

    /// Keep where the bar was drawn this frame, or that it was not drawn,
    /// which lets go of any hover and press on it.
    pub(in crate::ui) fn placed_now(&mut self, placed: Option<BarPlaced>) {
        if placed.is_none() {
            self.hovered = None;
            self.pressed = None;
        }
        self.placed = placed;
    }

    /// The bar's layer, fading in while the session's first frame draws.
    pub(in crate::ui) fn scene(&self, layer: LayerKey, entering: bool) -> LayerScene {
        let Some(placed) = &self.placed else {
            return LayerScene::default();
        };
        let motion = match entering {
            true => LayerMotion::From { opacity: 0.0, offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: INSTRUMENTS.enter },
            false => LayerMotion::None,
        };
        LayerScene { layers: vec![LayerSpec::painted(layer, placed.bounds(), true).with_motion(motion)] }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarControl, BarPlaced, BarState};
    use crate::render::{LogicalPoint, LogicalRect};

    const SNAP: usize = 2;
    const CLOSE: usize = 4;

    fn at(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x, y }
    }

    /// A bar with a toggle at 0 to 32 and Close at 40 to 72.
    fn bar() -> BarState {
        let control = |part, left| (BarControl { part, option: 0 }, LogicalRect { left, top: 0.0, right: left + 32.0, bottom: 32.0 });
        let placed = BarPlaced::with_controls(vec![control(SNAP, 0.0), control(CLOSE, 40.0)]);
        BarState { placed: Some(placed), ..BarState::default() }
    }

    #[test]
    fn a_click_chooses_a_control_only_when_it_ends_on_the_one_it_began_on() {
        let mut bar = bar();
        assert!(bar.press(at(10.0, 10.0)), "the bar keeps a press on it");
        assert_eq!(bar.release(at(50.0, 10.0)), None, "released on Close: nothing");
        assert!(!bar.holds_press(), "the press is over either way");
        bar.press(at(10.0, 10.0));
        assert_eq!(bar.release(at(12.0, 20.0)), Some(BarControl { part: SNAP, option: 0 }));
        bar.press(at(50.0, 10.0));
        assert_eq!(bar.release(at(50.0, 10.0)), Some(BarControl { part: CLOSE, option: 0 }));
        assert!(!bar.press(at(200.0, 300.0)), "off the bar the session takes it");
        assert_eq!(bar.release(at(200.0, 300.0)), None);
    }

    #[test]
    fn hover_and_press_let_go_when_the_bar_is_not_drawn() {
        let mut bar = bar();
        assert!(bar.hover(Some(at(10.0, 10.0))));
        assert!(!bar.hover(Some(at(12.0, 12.0))), "the same control");
        bar.press(at(10.0, 10.0));
        bar.placed_now(None);
        assert!(!bar.holds_press());
        assert_eq!(bar.hovered, None);
        assert!(bar.scene(crate::render::LayerKey(1), true).layers.is_empty(), "no bar, no layer");
    }
}
