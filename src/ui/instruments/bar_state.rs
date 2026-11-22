//! A tool's instrument bar across the frames of one overlay: where its
//! controls sat when last drawn (`BarPlaced`), and the one the pointer is on
//! or pressed, and the words of the tips its controls carry. A click
//! completes only on the control it began on; the hint's link to every
//! shortcut is a control of the bar. The bar rides a layer above the
//! overlay's base, which fades in with the session's first frame and out
//! with its close.

// -- Crate Imports --
use super::hint_list::HintLaid;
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

/// Where the bar's layer stands in the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPhase {
    /// The session's first frame: the bar fades in.
    Entering,
    Shown,
    /// The session is closing: the bar fades out over the frozen frame.
    Leaving,
}

/// Where the bar's plate, hint and controls sit, in the overlay's DIPs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct BarPlaced {
    pub(in crate::ui) plate: LogicalRect,
    pub(in crate::ui) hint: LogicalRect,
    /// What the hint shows and where its link sits.
    pub(super) laid: HintLaid,
    pub(super) parts: Vec<LogicalRect>,
    pub(super) controls: Vec<(BarControl, LogicalRect)>,
    /// The tip of each control that carries one.
    pub(super) tips: Vec<(BarControl, String)>,
    /// A menu open under one of the bar's controls.
    pub(super) menu: Option<LogicalRect>,
    /// A note's own plate under the hint.
    pub(in crate::ui) note: Option<LogicalRect>,
}

impl BarPlaced {
    /// The control under `point`.
    pub(in crate::ui) fn control_at(&self, point: LogicalPoint) -> Option<BarControl> {
        self.controls.iter().find(|(_, bounds)| bounds.contains(point)).map(|(control, _)| *control)
    }

    /// Whether `control` is on the bar.
    pub(in crate::ui) fn holds(&self, control: BarControl) -> bool {
        self.controls.iter().any(|(placed, _)| *placed == control)
    }

    /// Give `control` a tip: an option of a choice shown without its words.
    pub(in crate::ui) fn add_tip(&mut self, control: BarControl, words: &str) {
        self.tips.push((control, words.to_owned()));
    }

    /// Give every control and tip the control `renumber` makes of it, so a
    /// bar laid without some of its parts answers as the whole bar does.
    pub(in crate::ui) fn renumber(&mut self, renumber: impl Fn(BarControl) -> BarControl) {
        self.controls.iter_mut().for_each(|(control, _)| *control = renumber(*control));
        self.tips.iter_mut().for_each(|(control, _)| *control = renumber(*control));
    }

    /// Everything the bar paints, its shadow and an open menu included.
    pub(in crate::ui) fn bounds(&self) -> LogicalRect {
        let menu = self.menu.unwrap_or(self.plate);
        let note = self.note.unwrap_or(self.hint);
        LogicalRect {
            left: self.plate.left.min(self.hint.left).min(menu.left).min(note.left) - SHADOW_ROOM,
            top: self.plate.top - SHADOW_ROOM,
            right: self.plate.right.max(self.hint.right).max(menu.right).max(note.right) + SHADOW_ROOM,
            bottom: self.hint.bottom.max(menu.bottom).max(note.bottom) + SHADOW_ROOM,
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
    /// The hint shows no link to every shortcut: no settings window can
    /// open from here.
    pub(in crate::ui) no_link: bool,
}

impl BarState {
    /// A bar whose hint never shows the link to every shortcut.
    pub fn without_link() -> BarState {
        BarState { no_link: true, ..BarState::default() }
    }

    /// The words of the hint's link to every shortcut, `words`, or none.
    pub(in crate::ui) fn link_words<'a>(&self, words: &'a str) -> &'a str {
        if self.no_link { "" } else { words }
    }

    /// Whether `point` (overlay DIPs) is on the bar, its hint or its open
    /// menu.
    pub fn on_bar(&self, point: LogicalPoint) -> bool {
        self.placed.as_ref().is_some_and(|placed| {
            placed.plate.contains(point) || placed.hint.contains(point) || placed.menu.is_some_and(|menu| menu.contains(point))
        })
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

    /// The control the pointer is on, when it carries a tip.
    pub fn tipped_hover(&self) -> Option<BarControl> {
        let placed = self.placed.as_ref()?;
        self.hovered.filter(|hovered| placed.tips.iter().any(|(control, _)| control == hovered))
    }

    /// The tip of the control the pointer is on, with the control's place in
    /// the overlay's DIPs and the edge the tip stands under: the hint plate's
    /// bottom while the plate shows, else the bar's. The bar sits near the
    /// top of the screen, so a tip has no room over it.
    pub fn hovered_tip(&self) -> Option<(String, LogicalRect, f32)> {
        let (placed, hovered) = (self.placed.as_ref()?, self.hovered?);
        let words = placed.tips.iter().find(|(control, _)| *control == hovered)?;
        let bounds = placed.controls.iter().find(|(control, _)| *control == hovered)?;
        let hint_shown = placed.hint.bottom > placed.hint.top;
        let floor = if hint_shown { placed.hint.bottom } else { placed.plate.bottom };
        Some((words.1.clone(), bounds.1, floor))
    }

    /// The bar's layer: fading in while the session's first frame draws. Once
    /// the session closes it carries the fade-out its dropping (see
    /// `settled_scene`) plays; a bar that leaves a screen or hides for a drag
    /// is dropped at once.
    pub(in crate::ui) fn scene(&self, layer: LayerKey, phase: BarPhase) -> LayerScene {
        let Some(placed) = self.placed.as_ref() else {
            return LayerScene::default();
        };
        let motion = match phase {
            BarPhase::Entering => {
                LayerMotion::From { opacity: 0.0, offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: INSTRUMENTS.enter }
            }
            BarPhase::Shown | BarPhase::Leaving => LayerMotion::None,
        };
        let spec = LayerSpec::painted(layer, placed.bounds(), phase != BarPhase::Leaving).with_motion(motion);
        let spec = if phase == BarPhase::Leaving { spec.with_leave(INSTRUMENTS.exit) } else { spec };
        LayerScene { layers: vec![spec] }
    }

    /// The scene once painted, while the session closes: no layer, so the
    /// bar fades out over the frozen frame in the same commit.
    pub(in crate::ui) fn settled_scene(&self, phase: BarPhase) -> Option<LayerScene> {
        (phase == BarPhase::Leaving).then(LayerScene::default)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarControl, BarPhase, BarPlaced, BarState};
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
    fn a_tip_is_the_hovered_control_s_words_and_place_and_the_leaving_bar_has_no_layer() {
        let mut bar = bar();
        let tipped = BarControl { part: CLOSE, option: 0 };
        if let Some(placed) = bar.placed.as_mut() {
            placed.tips.push((tipped, "Close".to_owned()));
        }
        bar.hover(Some(at(10.0, 10.0)));
        assert_eq!(bar.tipped_hover(), None, "the snap toggle has no tip");
        assert_eq!(bar.hovered_tip(), None);
        bar.hover(Some(at(50.0, 10.0)));
        assert_eq!(bar.tipped_hover(), Some(tipped));
        let (words, place, floor) = bar.hovered_tip().expect("a tip");
        assert_eq!((words.as_str(), place.left, place.right), ("Close", 40.0, 72.0));
        assert_eq!(floor, 32.0, "no hint plate: the tip stands under the bar");
        if let Some(placed) = bar.placed.as_mut() {
            placed.hint = LogicalRect { left: 0.0, top: 38.0, right: 120.0, bottom: 62.0 };
        }
        assert_eq!(bar.hovered_tip().map(|tip| tip.2), Some(62.0), "under the hint plate while it shows");
        let layer = crate::render::LayerKey(1);
        let shown = bar.scene(layer, BarPhase::Shown);
        assert_eq!(shown.layers.len(), 1);
        assert!(shown.layers[0].leave.is_none(), "a bar that moves or hides for a drag drops at once");
        let closing = bar.scene(layer, BarPhase::Leaving);
        assert!(closing.layers[0].leave.is_some(), "a closing bar fades when its layer is dropped");
        assert_eq!(bar.settled_scene(BarPhase::Leaving), Some(Default::default()), "and it is dropped in the same commit");
        assert_eq!(bar.settled_scene(BarPhase::Shown), None);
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
        assert!(bar.scene(crate::render::LayerKey(1), BarPhase::Entering).layers.is_empty(), "no bar, no layer");
    }
}
