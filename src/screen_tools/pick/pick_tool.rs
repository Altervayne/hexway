//! Hexpick's tool over one session: where the pointer is and the colour a
//! pick would take there, for the loupe to show. A press picks the colour
//! under it, so a press that drags a little still picks where it went down;
//! Enter and Space pick the one under the pointer now. A pick ends the
//! session unless Shift was held, which keeps it open for the next.

// -- Crate Imports --
use super::super::session::frame_set::{FrameSet, Pixel, VirtualPoint, VirtualRect};
use super::super::session::session_state::Intent;
use super::sample::{picked_colour, sample_square};

/// What the host does after the tool heard something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickAction {
    Nothing,
    Redraw,
    /// A colour was picked at `at`; the session ends when `close`.
    Picked { colour: Pixel, at: VirtualPoint, close: bool },
}

/// Hexpick's state over one session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickTool {
    /// The side of the square of pixels a pick averages.
    sample_size: u8,
    pointer: Option<VirtualPoint>,
    colour: Option<Pixel>,
    /// The pixels the colour averages, cut to the pointer's screen.
    square: Option<VirtualRect>,
}

impl PickTool {
    pub fn new(sample_size: u8) -> PickTool {
        PickTool { sample_size, pointer: None, colour: None, square: None }
    }

    /// The square of pixels the colour is the average of.
    pub fn sampled(&self) -> Option<VirtualRect> {
        self.square
    }

    /// The pixel the pointer is on, while it is on a screen.
    pub fn pointer(&self) -> Option<VirtualPoint> {
        self.pointer
    }

    /// The colour a pick would take at the pointer.
    pub fn colour(&self) -> Option<Pixel> {
        self.colour
    }

    /// Fold one of the session's intents in.
    pub fn on_intent<Pixels: AsRef<[u8]>>(&mut self, intent: Intent, frames: &FrameSet<Pixels>) -> PickAction {
        match intent {
            Intent::Aim { at } | Intent::DragStarted { to: at, .. } | Intent::DragMoved { to: at, .. } => {
                self.aim(at, frames)
            }
            Intent::DragEnded { to: at, .. } | Intent::Click { at, .. } => self.aim(at, frames),
            // The pick is the press, at the pixel it went down on, whatever
            // the pointer does after.
            Intent::Press { at, shift } => {
                self.aim(at, frames);
                self.pick(!shift)
            }
            Intent::DragDropped | Intent::Nothing | Intent::Close(_) => PickAction::Nothing,
        }
    }

    /// Enter or Space: pick at the pointer now.
    pub fn pick_here(&self, close: bool) -> PickAction {
        self.pick(close)
    }

    /// Read the colour again from `frames`, which a new freeze replaced.
    pub fn refreshed<Pixels: AsRef<[u8]>>(&mut self, frames: &FrameSet<Pixels>) -> PickAction {
        match self.pointer {
            Some(at) => self.aim(at, frames),
            None => PickAction::Nothing,
        }
    }

    fn aim<Pixels: AsRef<[u8]>>(&mut self, at: VirtualPoint, frames: &FrameSet<Pixels>) -> PickAction {
        let screen = frames.frame_holding(at).map(|frame| frame.bounds());
        let colour = screen.and_then(|screen| picked_colour(frames, screen, at, self.sample_size));
        self.square = screen.map(|screen| sample_square(at, self.sample_size, screen)).filter(|_| colour.is_some());
        let moved = self.pointer.replace(at) != Some(at);
        let recoloured = std::mem::replace(&mut self.colour, colour) != colour;
        if moved || recoloured { PickAction::Redraw } else { PickAction::Nothing }
    }

    fn pick(&self, close: bool) -> PickAction {
        match (self.pointer, self.colour) {
            (Some(at), Some(colour)) => PickAction::Picked { colour, at, close },
            _ => PickAction::Nothing,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PickAction, PickTool};
    use crate::screen_tools::session::frame_set::{FrameSet, VirtualRect};
    use crate::screen_tools::session::session_state::{CloseReason, Intent};
    use crate::screen_tools::test_support::{GREY, ORANGE, painted, point};

    /// A screen of grey with an orange square at columns 10 to 19, rows 10 to 19.
    fn desk() -> FrameSet<Vec<u8>> {
        let square = VirtualRect { left: 10, top: 10, right: 20, bottom: 20 };
        FrameSet::new(vec![painted((0, 0), (40, 30), 96, GREY, &[(square, ORANGE)])])
    }

    #[test]
    fn aiming_reads_the_colour_under_the_pointer_and_asks_for_a_redraw_only_when_it_moved() {
        let desk = desk();
        let mut tool = PickTool::new(1);
        assert_eq!(tool.on_intent(Intent::Aim { at: point(12, 12) }, &desk), PickAction::Redraw);
        assert_eq!((tool.pointer(), tool.colour()), (Some(point(12, 12)), Some(ORANGE)));
        assert_eq!(tool.on_intent(Intent::Aim { at: point(12, 12) }, &desk), PickAction::Nothing);
        assert_eq!(tool.on_intent(Intent::Aim { at: point(13, 12) }, &desk), PickAction::Redraw, "the loupe moves with the pointer");
        assert_eq!(tool.on_intent(Intent::Aim { at: point(30, 12) }, &desk), PickAction::Redraw);
        assert_eq!(tool.colour(), Some(GREY));
        assert_eq!(tool.on_intent(Intent::Aim { at: point(90, 90) }, &desk), PickAction::Redraw, "off every screen");
        assert_eq!(tool.colour(), None);
        assert_eq!(tool.pick_here(true), PickAction::Nothing, "nothing to pick there");
    }

    #[test]
    fn a_press_picks_under_it_and_closes_unless_shift_was_held() {
        let desk = desk();
        let mut tool = PickTool::new(1);
        let press = |shift| Intent::Press { at: point(15, 15), shift };
        assert_eq!(tool.on_intent(press(false), &desk), PickAction::Picked { colour: ORANGE, at: point(15, 15), close: true });
        assert_eq!(tool.on_intent(press(true), &desk), PickAction::Picked { colour: ORANGE, at: point(15, 15), close: false });
        assert_eq!(tool.pick_here(true), PickAction::Picked { colour: ORANGE, at: point(15, 15), close: true });
        let release = Intent::Click { at: point(15, 15), shift: true };
        assert_eq!(tool.on_intent(release, &desk), PickAction::Nothing, "the release picks nothing more");
    }

    #[test]
    fn a_press_that_drags_a_little_still_picked_the_pixel_it_went_down_on() {
        let desk = desk();
        let mut tool = PickTool::new(1);
        let picked = tool.on_intent(Intent::Press { at: point(12, 12), shift: true }, &desk);
        assert_eq!(picked, PickAction::Picked { colour: ORANGE, at: point(12, 12), close: false });
        let from = point(12, 12);
        assert_eq!(tool.on_intent(Intent::DragStarted { from, to: point(30, 12) }, &desk), PickAction::Redraw);
        assert_eq!(tool.colour(), Some(GREY), "the loupe follows; the pick was made");
    }

    #[test]
    fn the_ring_outlines_the_square_cut_to_the_pointer_s_screen() {
        let desk = desk();
        let mut tool = PickTool::new(5);
        tool.on_intent(Intent::Aim { at: point(0, 0) }, &desk);
        assert_eq!(tool.sampled(), Some(VirtualRect { left: 0, top: 0, right: 3, bottom: 3 }));
        tool.on_intent(Intent::Aim { at: point(90, 90) }, &desk);
        assert_eq!(tool.sampled(), None, "off every screen");
    }

    #[test]
    fn a_drag_follows_the_pointer_and_picks_nothing() {
        let desk = desk();
        let mut tool = PickTool::new(1);
        let from = point(1, 1);
        assert_eq!(tool.on_intent(Intent::DragStarted { from, to: point(12, 12) }, &desk), PickAction::Redraw);
        assert_eq!(tool.on_intent(Intent::DragMoved { from, to: point(30, 12) }, &desk), PickAction::Redraw);
        assert_eq!(tool.on_intent(Intent::DragEnded { from, to: point(31, 12) }, &desk), PickAction::Redraw);
        assert_eq!(tool.on_intent(Intent::DragDropped, &desk), PickAction::Nothing);
        assert_eq!(tool.on_intent(Intent::Close(CloseReason::Cancelled), &desk), PickAction::Nothing);
    }

    #[test]
    fn a_new_freeze_is_read_again_at_the_same_pointer() {
        let mut tool = PickTool::new(1);
        assert_eq!(tool.refreshed(&desk()), PickAction::Nothing, "no pointer yet");
        tool.on_intent(Intent::Aim { at: point(12, 12) }, &desk());
        let plain = FrameSet::new(vec![painted((0, 0), (40, 30), 96, GREY, &[])]);
        assert_eq!(tool.refreshed(&plain), PickAction::Redraw);
        assert_eq!(tool.colour(), Some(GREY));
    }
}
