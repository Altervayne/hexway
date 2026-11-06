//! What Hexsnap's tool asks of UI Automation and takes from it: while Region
//! aims at a window, the window and the point to ask about; and an answer,
//! which the levels under the pointer take in at once. Nothing is asked
//! while a drag draws, a corner is dropped or an area is held. The frames'
//! visual boxes come late the same way, read after the overlay shows, and
//! neither moves what is lit.

// -- Crate Imports --
use super::super::session::frame_set::VirtualPoint;
use super::capture_kinds::{Desk, SnapMode};
use super::smart_area::{FoundElements, Outer};
use super::snap_tool::SnapTool;
use super::window_hits::HitWindow;

impl SnapTool {
    /// Whether Region aims at what is under the pointer.
    pub(super) fn aiming(&self) -> bool {
        self.mode == SnapMode::Region && self.drag.is_none() && self.anchor.is_none() && !self.held
    }

    /// The window lit under the pointer, by its handle's value, and the
    /// pointer: what UI Automation is asked about. `None` with no window
    /// there, or while Region does not aim.
    pub fn element_query(&self, windows: &[HitWindow]) -> Option<(isize, VirtualPoint)> {
        let Outer::Window(place) = self.levels.as_ref().filter(|_| self.aiming())?.outer else {
            return None;
        };
        Some((windows.get(place)?.id(), self.pointer?))
    }

    /// Take UI Automation's answer: the levels under the pointer are read
    /// again with it, and what was lit stays lit at its place among them, so
    /// a late answer never moves the highlight. Returns whether what shows
    /// changed.
    pub fn take_found<Pixels: AsRef<[u8]>>(&mut self, found: FoundElements, desk: Desk<'_, Pixels>) -> bool {
        self.found = Some(found);
        self.read_again(desk)
    }

    /// The frames' visual boxes are in `desk` now: as an answer of UI
    /// Automation, they never move what is lit. Returns whether what shows
    /// changed.
    pub fn take_boxes<Pixels: AsRef<[u8]>>(&mut self, desk: Desk<'_, Pixels>) -> bool {
        self.read_again(desk)
    }

    /// Read the levels under the pointer again, which has not moved: what
    /// was lit stays lit among them. The next move of the pointer lights the
    /// innermost, unless the person stepped.
    fn read_again<Pixels: AsRef<[u8]>>(&mut self, desk: Desk<'_, Pixels>) -> bool {
        let Some(at) = self.pointer.filter(|_| self.aiming()) else {
            return false;
        };
        let (levels_before, shown_before) = (self.levels.clone(), self.shown.clone());
        self.lit.frames_changed();
        self.aim(at, desk);
        self.shown != shown_before || self.levels != levels_before
    }

    /// What UI Automation last found.
    pub fn found(&self) -> Option<&FoundElements> {
        self.found.as_ref()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::box_index::BoxIndex;
    use super::super::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer, SnapStage};
    use super::super::control_roles::ControlRole;
    use super::super::selection::Taken;
    use super::super::smart_area::{ElementKind, FoundArea, FoundElements};
    use super::super::snap_tool::SnapTool;
    use super::super::window_hits::HitWindow;
    use crate::screen_tools::session::frame_set::{FrameSet, VirtualRect};
    use crate::screen_tools::session::session_state::Intent;
    use crate::screen_tools::test_support::{GREY, ORANGE, painted, point};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    fn control(left: i32, top: i32, right: i32, bottom: i32) -> FoundArea {
        let (name, windows_role) = ("Get started".to_owned(), "button".to_owned());
        FoundArea { area: area(left, top, right, bottom), name, role: Some(ControlRole::Button), windows_role }
    }

    fn found(window: isize) -> FoundElements {
        FoundElements { window, elements: vec![control(120, 120, 300, 300)] }
    }

    fn photo() -> SnapTool {
        SnapTool::new(SnapKind::Photo, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0)
    }

    #[test]
    fn a_late_answer_keeps_the_lit_rectangle_lit_at_its_new_depth() {
        let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[])]);
        let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
        let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
        let mut tool = photo();
        tool.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), desk);
        tool.take_found(found(7), desk);
        assert!(tool.step(true, desk), "into the control");
        let outer = control(110, 110, 490, 390);
        let more = FoundElements { window: 7, elements: vec![outer, control(120, 120, 300, 300), control(150, 150, 250, 250)] };
        tool.take_found(more, desk);
        assert_eq!(tool.shown().map(|shown| shown.area), Some(area(120, 120, 300, 300)), "the highlight stays put");
        assert!(tool.step(true, desk), "one level deeper is still there to step to");
        assert_eq!(tool.shown().map(|shown| shown.area), Some(area(150, 150, 250, 250)));
    }

    #[test]
    fn boxes_read_late_keep_the_lit_rectangle_lit_at_its_new_depth() {
        let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[(area(150, 150, 250, 230), ORANGE)])]);
        let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
        let mut tool = photo();
        tool.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), Desk { frames: &frames, windows: &windows, boxes: &[] });
        assert_eq!(tool.shown().map(|shown| shown.area), Some(area(100, 100, 500, 400)), "the window, before the boxes");
        let boxes: Vec<BoxIndex> = frames.frames().iter().map(BoxIndex::new).collect();
        let read = Desk { frames: &frames, windows: &windows, boxes: &boxes };
        assert!(tool.take_boxes(read), "the levels changed");
        assert_eq!(tool.shown().map(|shown| shown.area), Some(area(100, 100, 500, 400)), "the highlight stays put");
        assert!(tool.step(true, read), "the box is there to step to");
        assert_eq!(tool.shown().map(|shown| shown.taken), Some(Taken::Element(ElementKind::VisualBox)));
        assert!(tool.step(false, read) && !tool.take_boxes(read), "read again, nothing moves");
        let mut moved = photo();
        moved.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), Desk { boxes: &[], ..read });
        moved.take_boxes(read);
        moved.on_intent(Intent::Aim { at: point(201, 200) }, Held::default(), read);
        let innermost = moved.shown().map(|shown| shown.taken);
        assert_eq!(innermost, Some(Taken::Element(ElementKind::VisualBox)), "the next move lights the innermost");
    }

    /// What a click where the pointer is takes, when Enter takes the same.
    fn click_as_enter(tool: &SnapTool, desk: Desk<'_, Vec<u8>>) -> Option<SnapAction> {
        let at = tool.pointer().expect("aimed");
        let enter = tool.clone().take_shown();
        let click = tool.clone().on_intent(Intent::Click { at, shift: false }, Held::default(), desk);
        (click == enter).then_some(click)
    }

    #[test]
    fn a_click_where_the_pointer_is_takes_what_is_lit_as_enter_does_whatever_came_late() {
        let swatch = area(150, 150, 250, 230);
        let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[(swatch, ORANGE)])]);
        let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
        let boxes: Vec<BoxIndex> = frames.frames().iter().map(BoxIndex::new).collect();
        let (unread, read) = (Desk { frames: &frames, windows: &windows, boxes: &[] }, Desk { frames: &frames, windows: &windows, boxes: &boxes });
        let (window, take) = (area(100, 100, 500, 400), |area| Some(SnapAction::Capture(Some(area))));
        let mut tool = photo();
        tool.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), unread);
        tool.take_boxes(read);
        assert_eq!(click_as_enter(&tool, read), take(window), "the boxes landed under a still pointer");
        tool.on_intent(Intent::Aim { at: point(201, 200) }, Held::default(), read);
        assert_eq!(click_as_enter(&tool, read), take(swatch), "moved: the innermost");
        assert!(tool.step(false, read));
        assert_eq!(click_as_enter(&tool, read), take(window), "stepped out");
        tool.take_boxes(read);
        assert_eq!(click_as_enter(&tool, read), take(window), "read again, as after a new freeze");
        assert!(tool.step(true, read));
        assert_eq!(click_as_enter(&tool, read), take(swatch), "stepped back in");
        tool.on_intent(Intent::Aim { at: point(450, 120) }, Held::default(), read);
        assert_eq!(click_as_enter(&tool, read), take(window), "the blank page");
    }

    #[test]
    fn a_lit_child_window_stays_lit_when_a_late_box_alike_it_lands_inside_it() {
        let child = area(150, 150, 250, 230);
        let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[(area(152, 152, 248, 228), ORANGE)])]);
        let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[child], true)];
        let boxes: Vec<BoxIndex> = frames.frames().iter().map(BoxIndex::new).collect();
        let mut tool = photo();
        tool.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), Desk { frames: &frames, windows: &windows, boxes: &[] });
        assert_eq!(tool.shown().map(|shown| shown.area), Some(child));
        let read = Desk { frames: &frames, windows: &windows, boxes: &boxes };
        tool.take_boxes(read);
        assert_eq!(tool.shown().map(|shown| shown.area), Some(child), "the box 2 pixels inside never moves it");
        assert_eq!(click_as_enter(&tool, read), Some(SnapAction::Capture(Some(child))));
    }

    #[test]
    fn nothing_is_asked_while_a_drag_draws_a_corner_is_dropped_or_an_area_is_held() {
        let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[])]);
        let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
        let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
        let mut tool = photo();
        tool.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), desk);
        assert!(tool.element_query(&windows).is_some());
        tool.on_intent(Intent::DragStarted { from: point(200, 200), to: point(260, 260) }, Held::default(), desk);
        assert_eq!(tool.element_query(&windows), None, "dragging");
        tool.on_intent(Intent::DragDropped, Held::default(), desk);
        assert!(tool.element_query(&windows).is_some());
        assert!(tool.anchor_here());
        assert_eq!(tool.element_query(&windows), None, "anchored");
        assert!(tool.cancel(desk));
        assert!(tool.set_kind(SnapKind::Video, desk));
        tool.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), desk);
        assert!(tool.element_query(&windows).is_some());
        tool.take_shown();
        assert!(tool.held());
        assert_eq!(tool.element_query(&windows), None, "held");
    }

    #[test]
    fn region_asks_about_the_window_it_aims_at_and_takes_the_answer_as_a_level() {
        let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[])]);
        let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
        let desk = Desk { frames: &frames, windows: &windows, boxes: &[] };
        let mut tool = SnapTool::new(SnapKind::Photo, SnapMode::Region, SnapOffer { screens: 1, text: true, video: false }, 0);
        assert_eq!(tool.element_query(&windows), None, "nothing aimed at yet");
        tool.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), desk);
        assert_eq!(tool.stage(), SnapStage::AimQuiet, "a blank window has no element");
        assert_eq!(tool.element_query(&windows), Some((7, point(200, 200))));
        assert!(!tool.take_found(found(8), desk), "an answer about another window changes nothing");
        assert!(tool.take_found(found(7), desk), "the window now has a control to step into");
        assert_eq!(tool.stage(), SnapStage::AimWindow, "the window stays lit");
        assert!(tool.step(true, desk));
        let shown = tool.shown().map(|shown| (shown.area, shown.taken));
        assert_eq!(shown, Some((area(120, 120, 300, 300), Taken::Element(ElementKind::Automation(0)))));
        assert_eq!(tool.found().map(|found| found.elements[0].name.as_str()), Some("Get started"));
        tool.on_intent(Intent::Aim { at: point(50, 50) }, Held::default(), desk);
        assert_eq!(tool.element_query(&windows), None, "the desktop is no window to ask about");
        tool.set_mode(SnapMode::Window, desk);
        assert_eq!(tool.element_query(&windows), None, "only Region asks");
    }
}
