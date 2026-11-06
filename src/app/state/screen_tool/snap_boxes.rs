//! Hexsnap's visual boxes of the frames on show. They are read on the
//! capture worker once the overlays show, so an overlay never waits on them,
//! and they belong to the grab whose frames they were read from: frames
//! frozen again drop the old boxes at once and ask for their own, and boxes
//! of frames since replaced are dropped, so no box is ever looked for in
//! frames it was not read from. Until they come, smart selection has the
//! windows and child windows alone. Hexpick and Hexspan never ask.

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ToolKind;
use super::capture::BoxRequest;
use crate::platform::ImagePixels;
use crate::screen_tools::{BoxIndex, Frame, FrameSet, VirtualPoint};

/// The boxes of the frames of one grab, once read.
pub(super) struct SnapBoxes {
    /// The grab whose frames are on show.
    serial: u64,
    /// Each frame's boxes, in the frames' order; none until read.
    indexes: Vec<BoxIndex>,
}

impl SnapBoxes {
    /// None yet, for the frames of grab `serial`.
    pub(super) fn awaiting(serial: u64) -> SnapBoxes {
        SnapBoxes { serial, indexes: Vec::new() }
    }

    /// Take the boxes read from grab `serial`'s frames, only while those
    /// frames are on show. Returns whether they were taken.
    pub(super) fn take(&mut self, serial: u64, indexes: Vec<BoxIndex>) -> bool {
        let taken = serial == self.serial;
        if taken {
            self.indexes = indexes;
        }
        taken
    }

    /// Each frame's boxes, in the frames' order; empty until read.
    pub(super) fn indexes(&self) -> &[BoxIndex] {
        &self.indexes
    }
}

/// What the worker is asked for the frames of grab `serial`: Hexsnap's
/// tool alone reads boxes. The frames share their pixels with `frames`.
pub(super) fn box_request(kind: ToolKind, serial: u64, frames: &FrameSet<ImagePixels>) -> Option<BoxRequest> {
    if kind != ToolKind::Snap {
        return None;
    }
    let shared = |frame: &Frame<ImagePixels>| {
        let bounds = frame.bounds();
        let (width, height) = ((bounds.right - bounds.left) as u32, (bounds.bottom - bounds.top) as u32);
        let origin = VirtualPoint { x: bounds.left, y: bounds.top };
        Frame::new(origin, width, height, frame.dpi(), frame.pixels().clone())
    };
    let shared: Option<Vec<Frame<ImagePixels>>> = frames.frames().iter().map(shared).collect();
    Some(BoxRequest { serial, frames: shared? })
}

impl AppState {
    /// Ask the capture worker for the boxes of the session's frames, while
    /// Hexsnap is open.
    pub(super) fn request_boxes(&mut self) {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        let Some(request) = box_request(session.tool.kind(), session.boxes.serial, &session.frames) else {
            return;
        };
        if !self.screen_tool.capture.as_ref().is_some_and(|worker| worker.request_boxes(request)) {
            eprintln!("hexway: the capture worker stopped, so smart selection reads no boxes");
        }
    }

    /// The boxes of grab `serial`'s frames are read: taken while those frames
    /// are on show, and the tool reads them at once without moving what is
    /// lit.
    pub(super) fn take_boxes(&mut self, serial: u64, indexes: Vec<BoxIndex>) {
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        if session.boxes.take(serial, indexes) && self.with_snap(|tool, desk, _| tool.take_boxes(desk)) == Some(true) {
            self.invalidate_overlays();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SnapBoxes, box_request};
    use crate::app::state::screen_tool::active_tool::ToolKind;
    use crate::platform::ImagePixels;
    use crate::screen_tools::{BoxIndex, Frame, FrameSet, VirtualPoint};

    /// Two grey screens side by side, each with a darker card on it.
    fn frames() -> FrameSet<ImagePixels> {
        let screen = |left: i32| {
            let mut bytes = Vec::new();
            for row in 0..120 {
                for column in 0..200 {
                    let card = (40..160).contains(&column) && (30..90).contains(&row);
                    let grey = if card { 90 } else { 200 };
                    bytes.extend_from_slice(&[grey, grey, grey, 255]);
                }
            }
            let pixels = ImagePixels::new(200, 120, bytes).expect("whole");
            Frame::new(VirtualPoint { x: left, y: 0 }, 200, 120, 96, pixels).expect("a whole frame")
        };
        FrameSet::new(vec![screen(0), screen(200)])
    }

    fn read(frames: &FrameSet<ImagePixels>) -> Vec<BoxIndex> {
        frames.frames().iter().map(BoxIndex::new).collect()
    }

    #[test]
    fn hexpick_and_hexspan_never_ask_for_boxes_and_hexsnap_shares_its_pixels() {
        let frames = frames();
        assert!(box_request(ToolKind::Pick, 1, &frames).is_none());
        assert!(box_request(ToolKind::Span, 1, &frames).is_none());
        let request = box_request(ToolKind::Snap, 4, &frames).expect("Hexsnap asks");
        assert_eq!(request.serial, 4);
        assert_eq!(request.frames.len(), 2);
        for (asked, shown) in request.frames.iter().zip(frames.frames()) {
            assert_eq!((asked.bounds(), asked.dpi()), (shown.bounds(), shown.dpi()));
            assert!(std::ptr::eq(asked.pixels().bytes(), shown.pixels().bytes()), "the same bytes, not a copy");
        }
    }

    #[test]
    fn frames_frozen_again_drop_their_boxes_and_take_only_their_own() {
        let frames = frames();
        let mut boxes = SnapBoxes::awaiting(1);
        assert!(boxes.indexes().is_empty(), "none until read");
        assert!(boxes.take(1, read(&frames)));
        assert_eq!(boxes.indexes().len(), 2, "one per frame");
        let card = VirtualPoint { x: 300, y: 60 };
        assert_eq!(boxes.indexes()[1].boxes_at(card).first().map(|area| area.left), Some(240), "in the frames' order");
        boxes = SnapBoxes::awaiting(2);
        assert!(boxes.indexes().is_empty(), "the new frames have none yet");
        assert!(!boxes.take(1, read(&frames)), "the old frames' boxes come late and are dropped");
        assert!(boxes.indexes().is_empty());
        assert!(boxes.take(2, read(&frames)));
        assert_eq!(boxes.indexes().len(), 2);
    }
}
