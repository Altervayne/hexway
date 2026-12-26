//! What every window's glass shares on one thread: the compositor, started
//! when the first window asks for glass and kept until the studio is told to
//! let it go, and the dispatcher queue the compositor needs, joined once and
//! kept until the studio goes.
//!
//! A compositor that no longer answers, or will not draw the blur, is done
//! with: every window loses its glass at once, and nothing is started or made
//! until `try_again`. One that still answers and refuses a single window
//! costs that window alone its glass, when others stand or it was refused
//! before; the window too has to wait for `try_again`. A window holds one
//! lower target at a time, and what is taken off it lands only once the
//! message being handled is done, so the refused compositor is kept until
//! then and the next one never meets a window it still holds.
//!
//! Only what a call answers is a refusal. Of what the compositor does with it
//! later it tells the blur alone (`settled`): a clip it took and then cannot
//! draw is told by nobody.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

// -- Crate Imports --
use super::layer::{Layer, PaneLook, Slot};
use super::refusals::Refusals;
use super::plate::{PixelBlur, PlateFrame};
use crate::platform::WindowHandle;
use crate::render::Error;

/// What makes glass: Windows' compositor, or a test's stand-in.
pub trait GlassCompositor: Sized {
    /// What the thread needs once before any compositor starts.
    type Queue;
    type Pane: GlassPane;
    type Sprite: GlassSprite;

    fn join_thread() -> Result<Self::Queue, Error>;
    fn start() -> Result<Self, Error>;
    /// An empty pane under the content of `window`.
    fn pane(&self, window: WindowHandle) -> Result<Self::Pane, Error>;
    /// A sprite on `pane` that shows what is behind its window under `blur`.
    fn sprite(&self, pane: &Self::Pane, blur: PixelBlur) -> Result<Self::Sprite, Error>;
    /// Give `sprite` another blur.
    fn fill(&self, sprite: &Self::Sprite, blur: PixelBlur) -> Result<(), Error>;
    /// Have `blur` ready for sprites. Returns whether the compositor said
    /// that it draws it, rather than not knowing yet.
    fn prepare(&self, blur: PixelBlur) -> Result<bool, Error>;
    /// The same of every blur prepared so far.
    fn settled(&self) -> Result<bool, Error>;
    /// Whether it still makes anything, no window asked.
    fn answers(&self) -> bool;
}

/// One window's glass as its compositor shows it, taken off the window as it
/// drops.
pub trait GlassPane {
    /// Put the pane's top left at `offset` in the window.
    fn shift(&self, offset: (f32, f32)) -> Result<(), Error>;
}

/// One plate of a pane.
pub trait GlassSprite {
    /// Place and size the sprite and cut it to the plate.
    fn cut(&self, frame: &PlateFrame) -> Result<(), Error>;
    /// Show the sprite at `opacity`; at 0 it is not drawn at all.
    fn fade(&self, opacity: f32) -> Result<(), Error>;
}

/// The thread's glass. Cheap to clone: every clone is the same studio.
pub struct Studio<C: GlassCompositor> {
    desk: Rc<Desk<C>>,
}

/// Field order is drop order: the compositors go before their queue.
struct Desk<C: GlassCompositor> {
    slots: RefCell<Vec<Weak<Slot<C>>>>,
    compositor: RefCell<Option<Rc<C>>>,
    /// The compositor refused last, until what it held is off the windows.
    refused: RefCell<Option<Rc<C>>>,
    queue: RefCell<Option<C::Queue>>,
    failed: Cell<bool>,
    refusals: RefCell<Refusals>,
    /// Some window has to draw again: it lost its glass, or may ask for it.
    changed: Cell<bool>,
    /// The compositor does not know yet whether it draws a blur in use.
    unsettled: Cell<bool>,
    on_news: RefCell<Option<Box<dyn Fn()>>>,
}

impl<C: GlassCompositor> Clone for Studio<C> {
    fn clone(&self) -> Self {
        Studio { desk: Rc::clone(&self.desk) }
    }
}

impl<C: GlassCompositor> Default for Studio<C> {
    /// A studio that has started nothing.
    fn default() -> Self {
        let desk = Desk {
            slots: RefCell::default(),
            compositor: RefCell::new(None),
            refused: RefCell::new(None),
            queue: RefCell::new(None),
            failed: Cell::new(false),
            refusals: RefCell::default(),
            changed: Cell::new(false),
            unsettled: Cell::new(false),
            on_news: RefCell::new(None),
        };
        Studio { desk: Rc::new(desk) }
    }
}

impl<C: GlassCompositor> Studio<C> {
    /// Whether the compositor is done with and every window's glass went with
    /// it. Every window is solid until `try_again`.
    pub fn has_failed(&self) -> bool {
        self.desk.failed.get()
    }

    /// Have `told` run at each loss, and when there is something to look at
    /// again (`is_waiting`), from inside whatever call met it.
    pub fn on_news(&self, told: impl Fn() + 'static) {
        *self.desk.on_news.borrow_mut() = Some(Box::new(told));
    }

    /// Whether `try_again` has something to do though glass stands: a window
    /// was refused, or a blur in use may still fail.
    pub fn is_waiting(&self) -> bool {
        self.desk.unsettled.get() || self.desk.refusals.borrow().any_waits()
    }

    /// Whether windows have to draw again since this was last asked.
    pub fn take_changed(&self) -> bool {
        self.desk.changed.take()
    }

    /// Start another compositor after a loss, let refused windows ask again,
    /// and look at a blur that was not known to be drawn. Returns whether a
    /// compositor may give glass. Not to be called in the handler that met
    /// the loss: what the last one held is off the windows only once that is
    /// done.
    pub fn try_again(&self) -> bool {
        if self.desk.refusals.borrow_mut().let_ask() {
            self.desk.changed.set(true);
            // With no window left to say so, the compositor may be at fault.
            if !self.others_stand(None) {
                self.desk.compositor.take();
                self.desk.unsettled.set(false);
            }
        }
        if self.has_failed() {
            self.desk.refused.take();
            self.desk.failed.set(false);
            if let Err(error) = self.start() {
                self.lose(&error);
            }
        } else if self.desk.unsettled.get() {
            match self.running().map_or(Ok(true), |compositor| compositor.settled()) {
                Ok(settled) => self.desk.unsettled.set(!settled),
                Err(error) => self.lose(&error),
            }
        }
        !self.has_failed()
    }

    /// Something changed that may have been in the way of a refused window:
    /// it may ask again, as if it never had.
    pub fn forget_refusals(&self) {
        if self.desk.refusals.take().any_waits() {
            self.desk.changed.set(true);
        }
    }

    /// Take every window's glass away. The compositor stays, so a window that
    /// asks again in the same handler has it from the same one.
    pub fn clear(&self) {
        for slot in self.desk.slots.take() {
            if let Some(slot) = slot.upgrade() {
                slot.empty();
            }
        }
    }

    /// Let the compositor go, and forget a loss. Not to be called in the
    /// handler that cleared the windows, as with `try_again`.
    pub fn let_go(&self) {
        self.clear();
        self.desk.compositor.take();
        self.desk.refused.take();
        self.desk.refusals.take();
        self.desk.unsettled.set(false);
        self.desk.failed.set(false);
    }

    /// Glass under the content of `window`, standing as `look` says.
    pub(super) fn layer(&self, window: WindowHandle, look: PaneLook) -> Result<Layer<C>, Error> {
        if self.has_failed() || self.desk.refusals.borrow().waits(window) {
            return Err(Error::GlassFailed(0));
        }
        let ready = self
            .running()
            .map_or_else(|| self.start(), Ok)
            .and_then(|compositor| compositor.prepare(look.blur).map(|settled| (compositor, settled)));
        let (compositor, settled) = ready.inspect_err(|error| self.lose(error))?;
        let slot = Slot::holding(&*compositor, window, &look).inspect_err(|error| self.refuse(window, error))?;
        self.note(settled);
        let slot = Rc::new(slot);
        let mut slots = self.desk.slots.borrow_mut();
        slots.retain(|slot| slot.strong_count() > 0);
        slots.push(Rc::downgrade(&slot));
        Ok(Layer::new(slot, self.clone(), look))
    }

    pub(super) fn running(&self) -> Option<Rc<C>> {
        self.desk.compositor.borrow().clone()
    }

    fn start(&self) -> Result<Rc<C>, Error> {
        let mut queue = self.desk.queue.borrow_mut();
        if queue.is_none() {
            *queue = Some(C::join_thread()?);
        }
        let compositor = Rc::new(C::start()?);
        *self.desk.compositor.borrow_mut() = Some(Rc::clone(&compositor));
        Ok(compositor)
    }

    /// Whether a window other than `window` has glass.
    fn others_stand(&self, window: Option<WindowHandle>) -> bool {
        let slots = self.desk.slots.borrow();
        slots.iter().filter_map(Weak::upgrade).any(|slot| Some(slot.window()) != window && slot.stands())
    }

    /// Whether the blur just used is `settled`: one that is not is told, to
    /// be looked at again though no window may draw. One that is says nothing
    /// of the others.
    pub(super) fn note(&self, settled: bool) {
        if !settled && !self.desk.unsettled.replace(true) {
            self.tell();
        }
    }

    /// The compositor refused `window`: that window alone loses its glass, or
    /// every one, when nothing says that the compositor is not at fault.
    pub(super) fn refuse(&self, window: WindowHandle, error: &Error) {
        let answers = self.running().is_some_and(|compositor| compositor.settled().is_ok() && compositor.answers());
        if !answers {
            return self.lose(error);
        }
        let again = self.desk.refusals.borrow_mut().refuse(window);
        if !again && !self.others_stand(Some(window)) {
            return self.lose(error);
        }
        let slots: Vec<_> = self.desk.slots.borrow().iter().filter_map(Weak::upgrade).collect();
        slots.iter().filter(|slot| slot.window() == window).for_each(|slot| slot.empty());
        eprintln!("hexway: one window is refused its glass and is solid: {error}");
        self.desk.changed.set(true);
        self.tell();
    }

    fn tell(&self) {
        if let Some(told) = &*self.desk.on_news.borrow() {
            told();
        }
    }

    /// The compositor is done with: every window loses its glass, together.
    pub(super) fn lose(&self, error: &Error) {
        self.clear();
        *self.desk.refused.borrow_mut() = self.desk.compositor.take();
        self.desk.unsettled.set(false);
        self.desk.changed.set(true);
        if !self.desk.failed.replace(true) {
            eprintln!("hexway: glass is lost, windows are solid: {error}");
        }
        self.tell();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::fake::{FakeBlur, FakeCompositor, look, record, window};
    use super::Studio;
    use std::cell::Cell;
    use std::rc::Rc;

    type FakeStudio = Studio<FakeCompositor>;

    #[test]
    fn no_glass_asked_for_means_no_queue_and_no_compositor() {
        let record = record();
        let studio = FakeStudio::default();
        let copy = studio.clone();
        assert!(!studio.has_failed() && copy.try_again());
        copy.clear();
        copy.let_go();
        drop((studio, copy));
        assert_eq!(record.calls(), [""; 0]);
    }

    #[test]
    fn windows_share_one_compositor_and_the_last_to_go_may_come_back_in_the_same_handler() {
        let record = record();
        let studio = FakeStudio::default();
        let first = studio.layer(window(1), look(0)).expect("glass");
        let second = studio.layer(window(2), look(0)).expect("glass");
        assert_eq!((record.queues(), record.started(), record.panes()), (1, 1, 2));
        drop((first, second));
        assert_eq!((record.running(), record.panes()), (1, 0));
        let again = studio.layer(window(1), look(0)).expect("the same compositor, its release still on the way");
        assert_eq!(record.started(), 1);
        drop(again);
        record.end_handler();
        studio.let_go();
        assert_eq!((record.running(), record.left()), (0, 0), "let go when glass is not wanted");
        assert!(studio.layer(window(1), look(0)).is_ok());
        assert_eq!((record.queues(), record.started()), (1, 2), "the thread joins its queue once");
        drop(studio);
        assert_eq!((record.running(), record.left()), (0, 1), "the queue is left as the studio goes");
    }

    #[test]
    fn turning_glass_off_empties_every_window_even_one_nobody_draws() {
        let record = record();
        let studio = FakeStudio::default();
        let hidden = studio.layer(window(1), look(0)).expect("glass");
        studio.clear();
        assert!(!hidden.stands() && !studio.has_failed());
        assert_eq!((record.running(), record.panes()), (1, 0));
    }

    #[test]
    fn after_a_loss_the_windows_have_glass_again_from_one_new_compositor() {
        let record = record();
        let studio = FakeStudio::default();
        let told = Rc::new(Cell::new(0));
        let heard = Rc::clone(&told);
        studio.on_news(move || heard.set(heard.get() + 1));
        let mut layers = [1, 2, 3].map(|bits| studio.layer(window(bits), look(0)).expect("glass"));
        record.break_running();
        assert!(layers[1].follow(look(9)).is_err());
        assert_eq!((told.get(), record.panes(), record.running()), (1, 0, 1), "the old one is kept for its releases");
        assert!(layers[0].follow(look(9)).is_err() && told.get() == 1, "said once");
        record.end_handler();
        assert!(studio.try_again());
        let layers = [1, 2, 3].map(|bits| studio.layer(window(bits), look(0)).expect("glass again"));
        assert_eq!((record.started(), record.running(), record.panes()), (2, 1, 3));
        assert!(layers.iter().all(|layer| layer.stands()));
    }

    #[test]
    fn a_window_whose_release_has_not_landed_refuses_another_compositor() {
        let record = record();
        let studio = FakeStudio::default();
        let mut layer = studio.layer(window(1), look(0)).expect("glass");
        assert!(studio.layer(window(1), look(0)).is_err(), "a window takes one pane");
        assert!(studio.has_failed() && !layer.stands());
        assert!(studio.try_again());
        assert!(studio.layer(window(1), look(0)).is_err(), "too soon: this is what the wait is for");
        record.end_handler();
        assert!(studio.try_again() && studio.layer(window(1), look(0)).is_ok());
        assert!(layer.follow(look(1)).is_err(), "a layer lost stays lost");
        assert!(!studio.has_failed(), "and takes no other with it");
    }

    #[test]
    fn a_compositor_that_cannot_start_leaves_the_glass_failed_and_is_asked_once_a_try() {
        let record = record();
        let studio = FakeStudio::default();
        record.refuse_starts(true);
        assert!(studio.layer(window(1), look(0)).is_err() && studio.has_failed());
        assert!(!studio.try_again() && studio.has_failed(), "glass is not promised without a compositor");
        let tried = record.calls().len();
        assert!(studio.layer(window(2), look(0)).is_err());
        assert_eq!(record.calls().len(), tried, "nothing is tried meanwhile");
        record.refuse_starts(false);
        assert!(studio.try_again() && studio.layer(window(1), look(0)).is_ok());
    }

    #[test]
    fn one_bad_window_goes_solid_alone_and_the_good_ones_never_flash() {
        let record = record();
        let studio = FakeStudio::default();
        let mut good = [1, 2].map(|bits| studio.layer(window(bits), look(0)).expect("glass"));
        record.refuse_window(9);
        record.forget();
        for tries in 1..=3 {
            assert!(studio.layer(window(9), look(0)).is_err());
            assert!(studio.is_waiting() && studio.take_changed(), "it draws again, solid");
            assert!(studio.layer(window(9), look(0)).is_err(), "and waits for its next try");
            assert_eq!(record.calls().iter().filter(|call| *call == "pane 9").count(), tries);
            for layer in &mut good {
                layer.follow(look(0)).expect("still there");
            }
            record.end_handler();
            assert!(studio.try_again() && studio.take_changed());
        }
        assert!(!studio.has_failed() && record.started() == 1);
        assert_eq!(record.calls(), ["pane 9"; 3], "nothing of the good ones was touched");
        record.refuse_window(0);
        assert!(studio.layer(window(9), look(0)).is_ok(), "once it passes, it has glass too");
    }

    #[test]
    fn a_bad_window_that_asks_first_costs_the_others_one_try_and_no_more() {
        let record = record();
        let studio = FakeStudio::default();
        record.refuse_window(9);
        assert!(studio.layer(window(9), look(0)).is_err());
        assert!(studio.has_failed(), "nothing says yet that it is the window");
        for _ in 0..3 {
            record.end_handler();
            assert!(studio.try_again());
            assert!(studio.layer(window(9), look(0)).is_err() && !studio.has_failed());
            assert!(studio.layer(window(1), look(0)).is_ok(), "the window's own fault, the second time");
        }
    }

    #[test]
    fn a_good_window_refused_a_step_goes_alone_and_a_dead_compositor_takes_all() {
        let record = record();
        let studio = FakeStudio::default();
        let mut layers = [1, 2].map(|bits| studio.layer(window(bits), look(0)).expect("glass"));
        record.refuse_window(1);
        assert!(layers[0].follow(look(5)).is_err());
        assert!(!layers[0].stands() && layers[1].stands() && !studio.has_failed());
        record.refuse_window(0);
        record.break_running();
        assert!(layers[1].follow(look(5)).is_err() && studio.has_failed());
    }

    /// The one plate with a clip of its own.
    #[test]
    fn a_bite_refused_costs_its_window_the_glass_and_the_bars_none() {
        let record = record();
        let studio = FakeStudio::default();
        let bitten = || {
            let mut look = look(0);
            look.frames[0].bite = Some([140, -30, 200, 30]);
            look
        };
        let bars = [1, 2].map(|bits| studio.layer(window(bits), look(0)).expect("glass"));
        record.refuse_bites();
        for _ in 0..3 {
            assert!(studio.layer(window(9), bitten()).is_err());
            assert!(!studio.has_failed() && bars.iter().all(|bar| bar.stands()), "it is solid alone");
            assert_eq!((record.started(), record.panes()), (1, 2), "nothing of it is left");
            record.end_handler();
            assert!(studio.try_again());
        }
        drop(bars);
        studio.forget_refusals();
        assert!(studio.layer(window(9), bitten()).is_err() && studio.has_failed(), "alone, the first time, the compositor may be at fault");
        record.end_handler();
        assert!(studio.try_again() && studio.layer(window(9), bitten()).is_err());
        assert!(!studio.has_failed() && studio.layer(window(1), look(0)).is_ok(), "and the second time it is the window");
    }

    #[test]
    fn the_outline_of_what_hangs_from_a_bar_refused_costs_its_window_alone() {
        let record = record();
        let studio = FakeStudio::default();
        let mut hanging = look(0);
        let corner = crate::render::LogicalPoint { x: 0.0, y: 0.0 };
        hanging.frames[0].hanging = Some(crate::render::Hanging { line: 0.0, middle: 0.0, left: [corner; 8] });
        let panel = studio.layer(window(1), look(0)).expect("glass");
        record.refuse_bites();
        assert!(studio.layer(window(9), hanging).is_err());
        assert!(!studio.has_failed() && panel.stands());
    }

    #[test]
    fn a_window_waits_no_longer_once_something_changed() {
        let record = record();
        let studio = FakeStudio::default();
        let _good = studio.layer(window(1), look(0)).expect("glass");
        record.refuse_window(9);
        assert!(studio.layer(window(9), look(0)).is_err() && studio.take_changed());
        record.refuse_window(0);
        studio.forget_refusals();
        assert!(!studio.is_waiting() && studio.take_changed());
        assert!(studio.layer(window(9), look(0)).is_ok());
        studio.forget_refusals();
        assert!(!studio.take_changed(), "nothing waited");
    }

    #[test]
    fn a_blur_not_known_yet_is_told_once_and_looked_at_with_no_window_drawing() {
        let record = record();
        let studio = FakeStudio::default();
        let told = Rc::new(Cell::new(0));
        let heard = Rc::clone(&told);
        studio.on_news(move || heard.set(heard.get() + 1));
        record.set_blur(FakeBlur::Pending);
        let mut layer = studio.layer(window(1), look(0)).expect("glass, as far as is known");
        layer.follow(look(1)).expect("still");
        assert_eq!((told.get(), studio.is_waiting()), (1, true));
        assert!(studio.try_again() && studio.is_waiting(), "not known yet");
        record.set_blur(FakeBlur::Refused);
        assert!(!studio.try_again() && !layer.stands(), "a late no takes the glass");
        assert!(!studio.is_waiting() && studio.take_changed() && told.get() == 2);
        record.set_blur(FakeBlur::Drawn);
        record.end_handler();
        assert!(studio.try_again() && studio.layer(window(1), look(0)).is_ok() && !studio.is_waiting());
    }
}
