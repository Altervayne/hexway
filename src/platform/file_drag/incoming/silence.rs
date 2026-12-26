//! The end of a drag over the window whose program died: it says nothing more,
//! so one that goes silent with no button held is ended as one that left.

// -- Std Imports --
use std::cell::RefCell;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::IDropTargetHelper;

// -- Crate Imports --
use super::super::ThreadTimer;
use super::{DRAG, FileDrag, wake};
use crate::platform::window_region::mouse_button_held;

/// How long a drag says nothing, with no button held, before it is lost.
pub(super) const SILENCE: Duration = Duration::from_millis(1000);
const SILENCE_LOOK: Duration = Duration::from_millis(250);

thread_local! {
    pub(super) static HEARD: RefCell<Option<HeardDrag>> = const { RefCell::new(None) };
}

/// The drag over the window, whether it takes it or not.
pub(super) struct HeardDrag {
    /// What shows the drag's picture, while it does.
    picture: Option<IDropTargetHelper>,
    last: Instant,
    _timer: Option<ThreadTimer>,
}

impl HeardDrag {
    pub(super) fn begin(picture: Option<IDropTargetHelper>) {
        HEARD.set(Some(HeardDrag { picture, last: Instant::now(), _timer: ThreadTimer::every(SILENCE_LOOK, look_for_silence) }));
    }

    /// The drag is still there. Returns what shows its picture: nothing once
    /// it was taken for lost.
    pub(super) fn goes_on() -> Option<IDropTargetHelper> {
        let heard = HEARD.with_borrow_mut(|heard| {
            heard.as_mut().map(|drag| {
                drag.last = Instant::now();
                drag.picture.clone()
            })
        });
        heard.unwrap_or_else(|| {
            HeardDrag::begin(None);
            None
        })
    }

    /// The drag is over. Returns what still shows its picture.
    pub(super) fn end() -> Option<IDropTargetHelper> {
        HEARD.take().and_then(|drag| drag.picture)
    }

    /// Whether the drag is lost at `now`, a button being `held` or not.
    fn is_lost(held: bool, now: Instant) -> bool {
        !held && HEARD.with_borrow(|heard| heard.as_ref().is_some_and(|drag| now.saturating_duration_since(drag.last) >= SILENCE))
    }
}

/// End the drag over the window as one that left, if it is lost. One whose
/// program was only slow is taken up again by its next call, a drop included.
pub(super) fn end_lost_drag(held: bool, now: Instant) {
    if !HeardDrag::is_lost(held, now) {
        return;
    }
    if let Some(picture) = HeardDrag::end() {
        // SAFETY: a call without arguments, on the thread that made it.
        let _ = unsafe { picture.DragLeave() };
    }
    DRAG.set(Some(FileDrag::Left));
    wake();
}

unsafe extern "system" fn look_for_silence(_window: HWND, _message: u32, _timer: usize, _time: u32) {
    end_lost_drag(mouse_button_held(), Instant::now());
}
