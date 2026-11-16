//! The words Hexsnap's tool speaks in: the kind and mode of a capture,
//! where the overlay stands for its hint list, what the host does after a
//! gesture, the keys held with one, and what the tool reads from the desk.

// -- Crate Imports --
use super::super::session::frame_set::{FrameSet, VirtualRect};
use super::box_index::BoxIndex;
use super::window_hits::HitWindow;

/// Whether a capture is a still or a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapKind {
    Photo,
    Video,
}

/// What a capture takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapMode {
    Region,
    Window,
    Screen,
    AllScreens,
    Text,
}

/// Where the overlay stands, for the hint list under its bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapStage {
    /// Region, lighting a window that has elements to step into.
    AimWindow,
    /// Region, lighting an element.
    AimElement,
    /// Region, lighting a window with nothing inside to step to.
    AimQuiet,
    Drawing,
    /// A corner dropped by Space.
    Anchored,
    WindowMode,
    ScreenMode,
    AllScreensMode,
    TextMode,
    /// A video's area is held, for the pre-record bar.
    HeldVideo,
    /// A still's area is held, to be adjusted and taken.
    HeldPhoto,
    /// A Text area is held, to be adjusted and read.
    HeldText,
}

/// What the host does after the tool heard something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapAction {
    Nothing,
    Redraw,
    /// Take a still of the area, or of every screen at its place for `None`.
    Capture(Option<VirtualRect>),
    /// Read the text in the area.
    Recognize(VirtualRect),
    /// Hold the area, to be adjusted and then taken, read or recorded.
    HoldArea(VirtualRect),
    /// Record the held area.
    Record(VirtualRect),
    /// Close, and take a fresh grab after this many seconds.
    Delay(u8),
}

/// What a session offers: how many screens there are, and whether Text and
/// Video can be taken, each only where its engine is there to take it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapOffer {
    pub screens: usize,
    pub text: bool,
    pub video: bool,
}

/// The keys held with a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub control: bool,
    pub space: bool,
}

/// What the tool reads: the frozen frames, the windows at the freeze, top
/// first, and the visual boxes of each frame, in the frames' order: none
/// until they are read, after the overlay shows.
pub struct Desk<'a, Pixels> {
    pub frames: &'a FrameSet<Pixels>,
    pub windows: &'a [HitWindow],
    pub boxes: &'a [BoxIndex],
}

impl<Pixels> Clone for Desk<'_, Pixels> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Pixels> Copy for Desk<'_, Pixels> {}
