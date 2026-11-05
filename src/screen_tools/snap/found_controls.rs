//! What Hexsnap's tool asks of UI Automation and takes from it: while Region
//! aims at a window, the window and the point to ask about; and an answer,
//! which the levels under the pointer take in at once. Nothing is asked
//! while a drag draws, a corner is dropped or an area is held.

// -- Crate Imports --
use super::super::session::frame_set::VirtualPoint;
use super::capture_kinds::{Desk, SnapMode};
use super::selection::lit;
use super::smart_area::{FoundElements, Outer};
use super::snap_tool::SnapTool;
use super::window_hits::HitWindow;

impl SnapTool {
    /// Whether Region aims at what is under the pointer.
    fn aiming(&self) -> bool {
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
        let Some(at) = self.pointer.filter(|_| self.aiming()) else {
            return false;
        };
        let (levels_before, shown_before) = (self.levels.clone(), self.shown.clone());
        let lit_before = shown_before.as_ref().map(|shown| shown.area);
        self.aim(at, desk);
        let kept = self.levels.as_ref().and_then(|levels| {
            let depth = (0..=levels.deepest()).find(|depth| Some(levels.at_depth(*depth).0) == lit_before)?;
            Some((depth, lit(levels, depth)))
        });
        if let Some((depth, shown)) = kept {
            (self.depth, self.shown) = (depth, Some(shown));
        }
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
    use super::super::capture_kinds::{Desk, Held, SnapKind, SnapMode, SnapOffer, SnapStage};
    use super::super::control_roles::ControlRole;
    use super::super::selection::Taken;
    use super::super::smart_area::{ElementKind, FoundArea, FoundElements};
    use super::super::snap_tool::SnapTool;
    use super::super::window_hits::HitWindow;
    use crate::screen_tools::session::frame_set::{FrameSet, VirtualRect};
    use crate::screen_tools::session::session_state::Intent;
    use crate::screen_tools::test_support::{GREY, painted, point};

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
        let desk = Desk { frames: &frames, windows: &windows };
        let mut tool = photo();
        tool.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), desk);
        tool.take_found(found(7), desk);
        assert!(tool.step(true), "into the control");
        let outer = control(110, 110, 490, 390);
        let more = FoundElements { window: 7, elements: vec![outer, control(120, 120, 300, 300), control(150, 150, 250, 250)] };
        tool.take_found(more, desk);
        assert_eq!(tool.shown().map(|shown| shown.area), Some(area(120, 120, 300, 300)), "the highlight stays put");
        assert!(tool.step(true), "one level deeper is still there to step to");
        assert_eq!(tool.shown().map(|shown| shown.area), Some(area(150, 150, 250, 250)));
    }

    #[test]
    fn nothing_is_asked_while_a_drag_draws_a_corner_is_dropped_or_an_area_is_held() {
        let frames = FrameSet::new(vec![painted((0, 0), (600, 500), 96, GREY, &[])]);
        let windows = [HitWindow::new(7, area(100, 100, 500, 400), &[], true)];
        let desk = Desk { frames: &frames, windows: &windows };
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
        let desk = Desk { frames: &frames, windows: &windows };
        let mut tool = SnapTool::new(SnapKind::Photo, SnapMode::Region, SnapOffer { screens: 1, text: true, video: false }, 0);
        assert_eq!(tool.element_query(&windows), None, "nothing aimed at yet");
        tool.on_intent(Intent::Aim { at: point(200, 200) }, Held::default(), desk);
        assert_eq!(tool.stage(), SnapStage::AimQuiet, "a blank window has no element");
        assert_eq!(tool.element_query(&windows), Some((7, point(200, 200))));
        assert!(!tool.take_found(found(8), desk), "an answer about another window changes nothing");
        assert!(tool.take_found(found(7), desk), "the window now has a control to step into");
        assert_eq!(tool.stage(), SnapStage::AimWindow);
        assert!(tool.step(true));
        let shown = tool.shown().map(|shown| (shown.area, shown.taken));
        assert_eq!(shown, Some((area(120, 120, 300, 300), Taken::Element(ElementKind::Automation(0)))));
        assert_eq!(tool.found().map(|found| found.elements[0].name.as_str()), Some("Get started"));
        tool.on_intent(Intent::Aim { at: point(50, 50) }, Held::default(), desk);
        assert_eq!(tool.element_query(&windows), None, "the desktop is no window to ask about");
        tool.set_mode(SnapMode::Window, desk);
        assert_eq!(tool.element_query(&windows), None, "only Region asks");
    }
}
