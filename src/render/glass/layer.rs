//! One window's glass: its pane, a sprite for each plate, and how they stand
//! now. Only what differs from that is set, so a frame that moves nothing
//! sets nothing. A sprite whose plate went is hidden and kept for the next
//! plate that comes.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use super::plate::{PixelBlur, PlateFrame};
use super::studio::{GlassCompositor, GlassPane, GlassSprite, Studio};
use crate::platform::WindowHandle;
use crate::render::Error;
use crate::render::presence::Landing;

/// The window's presence as its glass follows it: the opacity, and the
/// offset in whole device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::render) struct PaneStand {
    pub(in crate::render) opacity: f32,
    pub(in crate::render) offset: (f32, f32),
}

/// Everything a pane shows.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::render) struct PaneLook {
    pub(super) blur: PixelBlur,
    pub(super) frames: Vec<PlateFrame>,
    pub(super) stand: PaneStand,
}

impl PaneLook {
    /// The opacity of `frame`'s sprite; one with nothing to show has none.
    fn opacity(&self, frame: &PlateFrame) -> f32 {
        if frame.shows { self.stand.opacity } else { 0.0 }
    }
}

/// A pane and its sprites on the running compositor. Field order is drop
/// order: closing the pane takes everything off the window.
struct Held<C: GlassCompositor> {
    sprites: Vec<C::Sprite>,
    pane: C::Pane,
}

impl<C: GlassCompositor> Held<C> {
    /// Show `look` in place of `shown`.
    fn show(&mut self, compositor: &C, shown: Option<&PaneLook>, look: &PaneLook) -> Result<(), Error> {
        if shown.is_some_and(|shown| shown.blur != look.blur) {
            for sprite in &self.sprites {
                compositor.fill(sprite, look.blur)?;
            }
        }
        for (index, frame) in look.frames.iter().enumerate() {
            if index == self.sprites.len() {
                self.sprites.push(compositor.sprite(&self.pane, look.blur)?);
            }
            let sprite = &self.sprites[index];
            let before = shown.and_then(|shown| shown.frames.get(index).map(|frame| (frame, shown.opacity(frame))));
            if before.is_none_or(|(before, _)| before != frame) {
                sprite.cut(frame)?;
            }
            if before.is_none_or(|(_, opacity)| opacity != look.opacity(frame)) {
                sprite.fade(look.opacity(frame))?;
            }
        }
        let shown_before = shown.map_or(0, |shown| shown.frames.len());
        for sprite in self.sprites.iter().take(shown_before).skip(look.frames.len()) {
            sprite.fade(0.0)?;
        }
        if shown.is_none_or(|shown| shown.stand.offset != look.stand.offset) {
            self.pane.shift(look.stand.offset)?;
        }
        Ok(())
    }
}

/// Where a layer's pane is held: the studio takes it away when the glass is
/// lost.
pub(super) struct Slot<C: GlassCompositor> {
    window: WindowHandle,
    held: RefCell<Option<Held<C>>>,
    /// Where the content comes to rest from a slide only the glass's steps
    /// take further.
    landing: RefCell<Option<Landing>>,
}

impl<C: GlassCompositor> Slot<C> {
    pub(super) fn holding(compositor: &C, window: WindowHandle, look: &PaneLook) -> Result<Slot<C>, Error> {
        let mut held = Held { sprites: Vec::new(), pane: compositor.pane(window)? };
        held.show(compositor, None, look)?;
        Ok(Slot { window, held: RefCell::new(Some(held)), landing: RefCell::new(None) })
    }

    pub(super) fn window(&self) -> WindowHandle {
        self.window
    }

    pub(super) fn stands(&self) -> bool {
        self.held.borrow().is_some()
    }

    /// Take the glass off its window; the release lands once the message
    /// being handled is done. A slide under way ends at its rest.
    pub(super) fn empty(&self) {
        drop(self.held.take());
        if let Some(landing) = self.landing.take() {
            landing.land();
        }
    }
}

/// A window's glass. Dropping it takes it off the window.
pub(in crate::render) struct Layer<C: GlassCompositor> {
    slot: Rc<Slot<C>>,
    studio: Studio<C>,
    look: PaneLook,
}

impl<C: GlassCompositor> Layer<C> {
    pub(super) fn new(slot: Rc<Slot<C>>, studio: Studio<C>, look: PaneLook) -> Layer<C> {
        Layer { slot, studio, look }
    }

    /// Whether the window has the glass, which a loss anywhere takes away.
    pub(super) fn stands(&self) -> bool {
        self.slot.stands()
    }

    /// Where the content rests once the slide under way is over; `None` when
    /// none is.
    pub(super) fn keep_landing(&self, landing: Option<Landing>) {
        self.slot.landing.replace(landing);
    }

    pub(super) fn rest(&self) -> Option<(f32, (f32, f32))> {
        self.slot.landing.borrow().as_ref().map(Landing::rest)
    }

    /// Show `look`. When the compositor refuses, this window's glass is
    /// lost, and maybe every window's.
    pub(super) fn follow(&mut self, look: PaneLook) -> Result<(), Error> {
        let compositor = self.studio.running().filter(|_| self.stands()).ok_or(Error::GlassFailed(0))?;
        let settled = compositor.prepare(look.blur).inspect_err(|error| self.studio.lose(error))?;
        let shown = self.slot.held.borrow_mut().as_mut().map_or(Ok(()), |held| held.show(&compositor, Some(&self.look), &look));
        shown.inspect_err(|error| self.studio.refuse(self.slot.window, error))?;
        self.look = look;
        self.studio.note(settled);
        Ok(())
    }

    /// As `follow`, for the presence alone.
    pub(super) fn stand(&mut self, stand: PaneStand) -> Result<(), Error> {
        let look = PaneLook { stand, ..self.look.clone() };
        self.follow(look)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::fake::{FakeBlur, FakeCompositor, look, plates, record, window};
    use super::super::studio::Studio;
    use super::{PaneLook, PaneStand};

    #[test]
    fn a_frame_that_changes_nothing_asks_nothing_and_a_moved_plate_only_what_moved() {
        let record = record();
        let studio = Studio::<FakeCompositor>::default();
        let mut layer = studio.layer(window(1), look(0)).expect("glass");
        assert_eq!(record.calls(), ["queue", "start", "pane 1", "sprite 30", "cut 0", "fade 1", "shift 0 0"]);
        record.forget();
        layer.follow(look(0)).expect("still there");
        assert_eq!(record.calls(), [""; 0]);
        layer.follow(look(6)).expect("grown");
        assert_eq!(record.calls(), ["cut 6"], "no new blur: the plate moved");
        record.forget();
        let mut blurred = look(6);
        blurred.blur.deviation = 60.0;
        layer.follow(blurred).expect("blurred");
        assert_eq!(record.calls(), ["fill 60"]);
    }

    #[test]
    fn a_slide_and_a_fade_move_the_whole_pane_and_leave_every_plate_its_shape() {
        let record = record();
        let studio = Studio::<FakeCompositor>::default();
        let mut layer = studio.layer(window(1), plates(&[4, 400])).expect("glass");
        record.forget();
        layer.stand(PaneStand { opacity: 0.5, offset: (0.0, -8.0) }).expect("sliding");
        assert_eq!(record.calls(), ["fade 0.5", "fade 0.5", "shift 0 -8"]);
        record.forget();
        let hidden = PaneStand { opacity: 0.0, offset: (0.0, -32.0) };
        layer.stand(hidden).expect("away");
        layer.follow(PaneLook { stand: hidden, ..plates(&[4, 390]) }).expect("grown while away");
        assert_eq!(record.calls(), ["fade 0", "fade 0", "shift 0 -32", "cut 390"], "a new plate keeps the presence");
    }

    #[test]
    fn plates_that_come_and_go_reuse_their_sprites() {
        let record = record();
        let studio = Studio::<FakeCompositor>::default();
        let mut layer = studio.layer(window(1), plates(&[0, 100, 200])).expect("glass");
        assert_eq!((record.panes(), record.sprites()), (1, 3), "one pane holds them all");
        record.forget();
        layer.follow(plates(&[0])).expect("two gone");
        assert_eq!(record.calls(), ["fade 0", "fade 0"]);
        record.forget();
        layer.follow(plates(&[0])).expect("still one");
        assert_eq!(record.calls(), [""; 0]);
        layer.follow(plates(&[0, 100])).expect("one back");
        assert_eq!(record.calls(), ["cut 100", "fade 1"], "no sprite is made again");
        let mut blurred = plates(&[0, 100]);
        blurred.blur.deviation = 45.0;
        record.forget();
        layer.follow(blurred).expect("blurred");
        assert_eq!(record.calls(), ["fill 45"; 3], "the hidden one too, for when it comes back");
        layer.follow(plates(&[])).expect("none");
        assert_eq!((record.panes(), record.sprites()), (1, 3));
    }

    #[test]
    fn a_plate_that_shows_nothing_has_no_opacity() {
        let record = record();
        let studio = Studio::<FakeCompositor>::default();
        let mut gone = look(0);
        gone.frames[0].shows = false;
        let mut layer = studio.layer(window(1), gone).expect("glass");
        assert!(record.calls().contains(&"fade 0".to_owned()));
        record.forget();
        layer.follow(look(0)).expect("on the window now");
        assert_eq!(record.calls(), ["cut 0", "fade 1"]);
    }

    #[test]
    fn a_compositor_that_refuses_a_step_loses_every_window_s_glass_and_none_is_made_by_the_frames_after() {
        let record = record();
        let studio = Studio::<FakeCompositor>::default();
        let mut first = studio.layer(window(1), look(0)).expect("glass");
        let mut second = studio.layer(window(2), look(0)).expect("glass");
        record.break_running();
        assert!(first.follow(look(1)).is_err());
        assert!(!first.stands() && !second.stands() && studio.has_failed());
        assert_eq!((record.started(), record.panes()), (1, 0));
        record.forget();
        for left in 2..60 {
            assert!(first.follow(look(left)).is_err() && second.follow(look(left)).is_err());
            assert!(studio.layer(window(1), look(left)).is_err());
        }
        assert_eq!(record.calls(), [""; 0], "a frame never starts another compositor");
    }

    #[test]
    fn a_blur_the_compositor_will_not_draw_is_every_window_s_loss() {
        let record = record();
        let studio = Studio::<FakeCompositor>::default();
        let mut layer = studio.layer(window(1), look(0)).expect("glass");
        let other = studio.layer(window(2), look(0)).expect("glass");
        record.set_blur(FakeBlur::Refused);
        assert!(layer.follow(look(0)).is_err());
        assert!(!layer.stands() && !other.stands() && studio.has_failed());
    }
}
