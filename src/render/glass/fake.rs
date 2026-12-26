//! A compositor that only writes down what it is asked, for the tests of the
//! studio and its layers. As Windows does, it refuses a second pane on a
//! window, and a window another compositor closed its pane on in the same
//! handler. Each test thread has its own record.

// -- Std Imports --
use std::cell::{Cell, RefCell};

// -- Crate Imports --
use super::layer::{PaneLook, PaneStand};
use super::plate::{GlassCorners, PixelBlur, PlateFrame};
use super::studio::{GlassCompositor, GlassPane, GlassSprite};
use crate::platform::WindowHandle;
use crate::render::Error;

const NOTHING: Counts = Counts { queues: 0, left: 0, started: 0, running: 0, panes: 0, sprites: 0 };

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COUNTS: Cell<Counts> = const { Cell::new(NOTHING) };
    static REFUSED: Cell<bool> = const { Cell::new(false) };
    static BLUR: Cell<FakeBlur> = const { Cell::new(FakeBlur::Drawn) };
    /// The window every pane and step of which is refused, or none.
    static BAD_WINDOW: Cell<isize> = const { Cell::new(0) };
    /// Whether a plate with an outline of its own is refused its cut.
    static NO_BITES: Cell<bool> = const { Cell::new(false) };
    /// Every compositor up to this number no longer answers.
    static BROKEN: Cell<usize> = const { Cell::new(0) };
    /// The windows that hold a pane, each with its compositor.
    static OPEN: RefCell<Vec<(isize, usize)>> = const { RefCell::new(Vec::new()) };
    /// Those whose pane was closed in the handler under way.
    static CLOSING: RefCell<Vec<(isize, usize)>> = const { RefCell::new(Vec::new()) };
}

/// What the compositor says of its blurs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FakeBlur {
    Drawn,
    Pending,
    Refused,
}

#[derive(Clone, Copy)]
struct Counts {
    queues: usize,
    left: usize,
    started: usize,
    running: usize,
    panes: usize,
    sprites: usize,
}

fn count(change: impl FnOnce(&mut Counts)) {
    let mut counts = COUNTS.get();
    change(&mut counts);
    COUNTS.set(counts);
}

fn write(call: impl Into<String>) {
    CALLS.with_borrow_mut(|calls| calls.push(call.into()));
}

/// This thread's record.
pub(super) struct Record;

/// This thread's record, begun anew.
pub(super) fn record() -> Record {
    CALLS.take();
    COUNTS.set(NOTHING);
    REFUSED.set(false);
    BLUR.set(FakeBlur::Drawn);
    BAD_WINDOW.set(0);
    NO_BITES.set(false);
    BROKEN.set(0);
    OPEN.take();
    CLOSING.take();
    Record
}

impl Record {
    pub(super) fn calls(&self) -> Vec<String> {
        CALLS.with_borrow(Vec::clone)
    }
    pub(super) fn forget(&self) {
        CALLS.take();
    }
    pub(super) fn queues(&self) -> usize {
        COUNTS.get().queues
    }
    pub(super) fn left(&self) -> usize {
        COUNTS.get().left
    }
    pub(super) fn started(&self) -> usize {
        COUNTS.get().started
    }
    pub(super) fn running(&self) -> usize {
        COUNTS.get().running
    }
    pub(super) fn panes(&self) -> usize {
        COUNTS.get().panes
    }
    pub(super) fn sprites(&self) -> usize {
        COUNTS.get().sprites
    }
    pub(super) fn refuse_starts(&self, refused: bool) {
        REFUSED.set(refused);
    }
    pub(super) fn set_blur(&self, blur: FakeBlur) {
        BLUR.set(blur);
    }
    /// Refuse `window` alone from now on; zero refuses none.
    pub(super) fn refuse_window(&self, window: isize) {
        BAD_WINDOW.set(window);
    }
    /// Refuse to cut any plate to an outline of its own from now on.
    pub(super) fn refuse_bites(&self) {
        NO_BITES.set(true);
    }
    /// Every compositor started so far stops answering.
    pub(super) fn break_running(&self) {
        BROKEN.set(self.started());
    }
    /// The message being handled is done: every close lands.
    pub(super) fn end_handler(&self) {
        CLOSING.take();
    }
}

pub(super) fn window(bits: isize) -> WindowHandle {
    WindowHandle::for_test(bits)
}

/// A pane at rest with a sprite at each of `lefts`, in pixels.
pub(super) fn plates(lefts: &[i32]) -> PaneLook {
    let frame = |left: &i32| PlateFrame {
        offset: (*left, 0),
        size: (300, 200),
        clip: [90, 90, 210, 110],
        radii: GlassCorners::rounded(8.0),
        bite: None,
        hanging: None,
        shows: true,
    };
    PaneLook {
        blur: PixelBlur { deviation: 30.0, saturation: 1.0 },
        frames: lefts.iter().map(frame).collect(),
        stand: PaneStand { opacity: 1.0, offset: (0.0, 0.0) },
    }
}

/// `plates` with one sprite.
pub(super) fn look(left: i32) -> PaneLook {
    plates(&[left])
}

pub(super) struct FakeCompositor {
    number: usize,
}

pub(super) struct FakeQueue;

pub(super) struct FakePane {
    number: usize,
    window: isize,
}

pub(super) struct FakeSprite {
    number: usize,
    window: isize,
}

fn answer(number: usize, window: isize) -> Result<(), Error> {
    if number > BROKEN.get() && window != BAD_WINDOW.get() { Ok(()) } else { Err(Error::GlassFailed(1)) }
}

impl GlassCompositor for FakeCompositor {
    type Queue = FakeQueue;
    type Pane = FakePane;
    type Sprite = FakeSprite;

    fn join_thread() -> Result<FakeQueue, Error> {
        write("queue");
        count(|counts| counts.queues += 1);
        Ok(FakeQueue)
    }

    fn start() -> Result<FakeCompositor, Error> {
        write("start");
        if REFUSED.get() {
            return Err(Error::GlassFailed(2));
        }
        count(|counts| {
            counts.started += 1;
            counts.running += 1;
        });
        Ok(FakeCompositor { number: COUNTS.get().started })
    }

    fn pane(&self, window: WindowHandle) -> Result<FakePane, Error> {
        let window = window.hwnd().0 as isize;
        write(format!("pane {window}"));
        answer(self.number, window)?;
        let taken = OPEN.with_borrow(|open| open.iter().any(|(holder, _)| *holder == window));
        let leaving = CLOSING.with_borrow(|closing| closing.iter().any(|(held, by)| *held == window && *by != self.number));
        if taken || leaving {
            return Err(Error::GlassFailed(3));
        }
        OPEN.with_borrow_mut(|open| open.push((window, self.number)));
        count(|counts| counts.panes += 1);
        Ok(FakePane { number: self.number, window })
    }

    fn sprite(&self, pane: &FakePane, blur: PixelBlur) -> Result<FakeSprite, Error> {
        assert_eq!(pane.number, self.number, "a pane is filled by its own compositor");
        write(format!("sprite {}", blur.deviation));
        answer(self.number, pane.window)?;
        count(|counts| counts.sprites += 1);
        Ok(FakeSprite { number: self.number, window: pane.window })
    }

    fn fill(&self, sprite: &FakeSprite, blur: PixelBlur) -> Result<(), Error> {
        assert_eq!(sprite.number, self.number, "a sprite is filled by its own compositor");
        write(format!("fill {}", blur.deviation));
        answer(self.number, sprite.window)
    }

    fn prepare(&self, _blur: PixelBlur) -> Result<bool, Error> {
        self.settled()
    }

    fn settled(&self) -> Result<bool, Error> {
        if BLUR.get() == FakeBlur::Refused { Err(Error::GlassFailed(4)) } else { Ok(BLUR.get() == FakeBlur::Drawn) }
    }

    fn answers(&self) -> bool {
        self.number > BROKEN.get()
    }
}

impl GlassPane for FakePane {
    fn shift(&self, offset: (f32, f32)) -> Result<(), Error> {
        write(format!("shift {} {}", offset.0, offset.1));
        answer(self.number, self.window)
    }
}

impl GlassSprite for FakeSprite {
    fn cut(&self, frame: &PlateFrame) -> Result<(), Error> {
        write(format!("cut {}", frame.offset.0));
        if (frame.bite.is_some() || frame.hanging.is_some()) && NO_BITES.get() {
            return Err(Error::GlassFailed(5));
        }
        answer(self.number, self.window)
    }

    fn fade(&self, opacity: f32) -> Result<(), Error> {
        write(format!("fade {opacity}"));
        answer(self.number, self.window)
    }
}

impl Drop for FakePane {
    fn drop(&mut self) {
        write("close");
        let place = (self.window, self.number);
        OPEN.with_borrow_mut(|open| open.retain(|held| *held != place));
        CLOSING.with_borrow_mut(|closing| closing.push(place));
        count(|counts| counts.panes -= 1);
    }
}

impl Drop for FakeSprite {
    fn drop(&mut self) {
        count(|counts| counts.sprites -= 1);
    }
}

impl Drop for FakeCompositor {
    fn drop(&mut self) {
        write("stop");
        count(|counts| counts.running -= 1);
    }
}

impl Drop for FakeQueue {
    fn drop(&mut self) {
        count(|counts| counts.left += 1);
    }
}
