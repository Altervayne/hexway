//! Which form a dock that spreads out is to have, and how it goes there, pure:
//! spread while a window stands on the strip kept for it, floating else. At
//! full motion the plate goes by itself; with fades alone the dock goes out,
//! takes its other form out of sight and comes back; with none, or before it
//! shows, it is there at once.

// -- Crate Imports --
use crate::platform::ScreenRectangle;
use crate::render::MotionScale;

/// How far, in DIPs, a window that stands on the strip may end from it, or from
/// the side or the top of its screen: one that keeps to its own lines of text
/// or to its borders is not to the pixel where it was snapped.
pub(super) const NEAR: f32 = 8.0;

/// What a window stands on along one dock.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ground {
    pub(super) screen: ScreenRectangle,
    /// Where windows end to the sides and above, and on the strip kept for the
    /// dock.
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) foot: i32,
    pub(super) near: i32,
}

/// Whether a window at `frame`, `maximized` or not, stands on `ground`:
/// maximized on its screen, or down to the strip along one of its sides or
/// from its top, as a half, a bottom quarter or the middle one of three is.
pub(super) fn stands(frame: ScreenRectangle, maximized: bool, ground: Ground) -> bool {
    let (across, down) = ((frame.left + frame.right) / 2, (frame.top + frame.bottom) / 2);
    let screen = ground.screen;
    if across < screen.left || across >= screen.right || down < screen.top || down >= screen.bottom {
        return false;
    }
    let at_side = frame.left <= ground.left + ground.near || frame.right >= ground.right - ground.near;
    let placed = at_side || frame.top <= ground.top + ground.near;
    maximized || (placed && (frame.bottom - ground.foot).abs() <= ground.near)
}

/// Whether any of the windows `counted` stands on `ground`.
pub(super) fn any_stands(counted: &[(isize, ScreenRectangle)], maximized: impl Fn(isize) -> bool, ground: Ground) -> bool {
    counted.iter().any(|(window, frame)| stands(*frame, maximized(*window), ground))
}

/// What a dock does now to come to its form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    /// Nothing: it has it, or is on its way.
    Stay,
    /// Go out of sight, to take it there.
    FadeOut,
    /// Come back into sight as it is.
    ComeBack,
    /// Take it, `travels` or at once.
    Take { wide: bool, travels: bool },
}

/// The form a dock fades out for, spread or not, while it does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app::state) struct Turning(Option<bool>);

impl Turning {
    /// The windows ask a dock that is `spread` or not to be `wide`; it is
    /// `shown`, or not on screen yet.
    pub(super) fn weighed(&mut self, spread: bool, wide: bool, shown: bool, motion: MotionScale) -> Turn {
        if self.0 == Some(wide) {
            return Turn::Stay;
        }
        if spread == wide {
            return if self.0.take().is_some() { Turn::ComeBack } else { Turn::Stay };
        }
        if motion == MotionScale::Reduced && shown {
            self.0 = Some(wide);
            return Turn::FadeOut;
        }
        // A bar that is not up yet has nothing to move from.
        Turn::Take { wide, travels: motion.travels() && shown }
    }

    /// The dock is out of sight: the form it takes there.
    pub(super) fn gone(&mut self) -> Option<bool> {
        self.0.take()
    }

    /// Docks spread no more. `hides` tells, for one that hides now, whether it
    /// is out: one that is away comes back by its own slide, and any other that
    /// was fading comes back at once.
    pub(super) fn ended(&mut self, hides: Option<bool>) -> Turn {
        let faded = self.0.take().is_some();
        if faded && hides != Some(false) { Turn::ComeBack } else { Turn::Stay }
    }
}
