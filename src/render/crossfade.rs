//! A window's crossfade from its last frame when the colours switch between
//! light and dark. The device asks one fade of the frames drawn next; each
//! surface takes it once, at its next frame, only while it shows and keeps
//! its size. The frame on screen moves to a visual of its own, a child of the
//! base visual, so it covers the base content and stays under the layers,
//! and fades out; the new frame draws into a fresh surface. A frame drawn
//! during the fade lands under it, so the old frame fades over whatever the
//! window shows by then. The device holds every fading visual until its fade
//! has run, so a rebuilt device holds none.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::IDCompositionVisual;

// -- Crate Imports --
use super::Error;
use super::composition::create_composition_surface;
use super::device::RenderDevice;
use super::layers::{Timing, animate_property};
use super::render_context::draw_error;
use super::surface::WindowSurface;
use crate::platform::PhysicalSize;

/// How long after the switch a frame still takes the fade; a surface first
/// drawn later shows the new colours at once.
const REQUEST_LIFETIME: Duration = Duration::from_millis(250);

/// How long a fading visual is held past its fade: the fade starts with the
/// frame's commit, after the frame has drawn.
const COMMIT_SLACK: Duration = Duration::from_millis(100);

/// One switch's fade, asked of the frames drawn next.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Request {
    generation: u64,
    timing: Timing,
    at: Instant,
}

/// The fade asked of the next frames, and every visual still fading with
/// when its fade has run. Generic over what fades, so the bookkeeping runs
/// without a device.
pub(super) struct CrossfadeBook<Fading> {
    generation: u64,
    request: Option<Request>,
    fading: Vec<(Fading, Instant)>,
}

impl<Fading> Default for CrossfadeBook<Fading> {
    fn default() -> Self {
        CrossfadeBook { generation: 0, request: None, fading: Vec::new() }
    }
}

impl<Fading> CrossfadeBook<Fading> {
    /// Ask the frames drawn from `now` on for a fade over `timing`.
    fn ask(&mut self, timing: Timing, now: Instant) {
        self.generation += 1;
        self.request = Some(Request { generation: self.generation, timing, at: now });
    }

    /// The fade a frame drawn at `now` takes, and its number, for a surface
    /// whose last fade taken is numbered `seen`: the one asked, while fresh,
    /// once.
    fn offered(&self, seen: u64, now: Instant) -> Option<(u64, Timing)> {
        self.request
            .filter(|request| request.generation != seen)
            .filter(|request| now.saturating_duration_since(request.at) <= REQUEST_LIFETIME)
            .map(|request| (request.generation, request.timing))
    }

    fn hold(&mut self, fading: Fading, ends: Instant) {
        self.fading.push((fading, ends));
    }

    /// Hand back what has faded by `now`, and how long until the rest has
    /// and no frame can take the fade asked any more: `None` when nothing is
    /// left to wait for.
    fn release_ended(&mut self, now: Instant) -> (Vec<Fading>, Option<Duration>) {
        let (ended, kept): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.fading).into_iter().partition(|(_, ends)| *ends <= now);
        self.fading = kept;
        let last_taken = self
            .request
            .map(|request| request.at + REQUEST_LIFETIME + request.timing.delay + request.timing.duration + COMMIT_SLACK);
        let last = self.fading.iter().map(|(_, ends)| *ends).chain(last_taken).max();
        let wait = last.filter(|last| *last > now).map(|last| last - now);
        (ended.into_iter().map(|(fading, _)| fading).collect(), wait)
    }
}

/// A fading visual and the base visual it sits on.
pub(super) struct FadingVisual {
    parent: IDCompositionVisual,
    visual: IDCompositionVisual,
}

/// The device's crossfades.
pub(super) type Crossfades = CrossfadeBook<FadingVisual>;

/// What a surface knows of the device's fades: the number of the last one it
/// took, and the size of the frame on screen.
#[derive(Default)]
pub(super) struct SurfaceCrossfade {
    seen: u64,
    opened: bool,
    pub(super) shown_size: Option<PhysicalSize>,
}

impl SurfaceCrossfade {
    /// The window turned visible after being hidden: it was not showing when
    /// any fade asked so far was requested, so its next frame takes none.
    pub(super) fn opened(&mut self) {
        self.opened = true;
    }

    /// The fade the frame drawn at `now` takes: the book's, unless this
    /// surface opened since it last drew, which skips every fade asked so far.
    fn offered<Fading>(&mut self, book: &CrossfadeBook<Fading>, now: Instant) -> Option<(u64, Timing)> {
        if std::mem::take(&mut self.opened) {
            self.seen = book.generation;
            return None;
        }
        let offered = book.offered(self.seen, now)?;
        self.seen = offered.0;
        Some(offered)
    }
}

impl RenderDevice {
    /// Ask the next frame of every shown surface, drawn soon, to fade its
    /// last frame out over `timing`.
    pub fn crossfade_next_frames(&self, timing: Timing) {
        self.crossfades.borrow_mut().ask(timing, Instant::now());
    }

    /// Remove every visual whose fade has run, committed, and say how long
    /// until the rest have run: `None` when nothing is left.
    pub fn settle_crossfades(&self) -> Result<Option<Duration>, Error> {
        let (ended, wait) = self.crossfades.borrow_mut().release_ended(Instant::now());
        if ended.is_empty() {
            return Ok(wait);
        }
        // Every one is removed even when one fails, so none stays behind.
        let mut removed = Ok(());
        for fading in &ended {
            // SAFETY: a visual of this device, removed from the one it joined.
            let result = unsafe { fading.parent.RemoveVisual(&fading.visual) };
            removed = removed.and(result.map_err(draw_error));
        }
        // SAFETY: presents the removals on this device.
        let committed = unsafe { self.composition_device().Commit() }.map_err(draw_error);
        removed.and(committed).map(|()| wait)
    }
}

impl WindowSurface {
    /// Before a frame: when the device asks a fade this surface has not
    /// taken, and it shows a frame at its current size, that frame moves to a
    /// visual over the base content and fades out, and the new frame draws
    /// into a fresh surface. Lands with the frame's commit.
    pub(super) fn take_crossfade(&mut self, render_device: &RenderDevice) -> Result<(), Error> {
        let now = Instant::now();
        let offered = self.crossfade.offered(&render_device.crossfades.borrow(), now);
        let Some((_, timing)) = offered else {
            return Ok(());
        };
        let (_, size) = self.scale_and_size();
        let fades = self.presence.is_visible() && self.crossfade.shown_size == Some(size);
        let Some(shown) = self.shown.clone().filter(|_| fades) else {
            return Ok(());
        };
        if self.staged.is_none() {
            self.staged = Some(create_composition_surface(&self.composition_device, size, self.opacity)?);
        }
        let device = &self.composition_device;
        // SAFETY: fresh objects of this surface's composition device; the
        // visual shows the old frame's surface and joins the base visual.
        let visual = unsafe {
            let visual = device.CreateVisual().map_err(draw_error)?;
            let effect = device.CreateEffectGroup().map_err(draw_error)?;
            visual.SetContent(&shown).map_err(draw_error)?;
            visual.SetEffect(&effect).map_err(draw_error)?;
            animate_property(
                device,
                1.0,
                0.0,
                timing,
                |value| effect.SetOpacity2(value),
                |animation| effect.SetOpacity(animation),
            )?;
            self.base.AddVisual(&visual, false, None).map_err(draw_error)?;
            visual
        };
        let ends = now + timing.delay + timing.duration + COMMIT_SLACK;
        let fading = FadingVisual { parent: self.base.clone(), visual };
        render_device.crossfades.borrow_mut().hold(fading, ends);
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COMMIT_SLACK, CrossfadeBook, REQUEST_LIFETIME, SurfaceCrossfade};
    use crate::render::{Easing, Timing};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    const FADE: Timing = Timing::new(120, Easing::Accelerate);

    fn millis(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn each_surface_takes_a_switch_s_fade_once_and_only_while_it_is_fresh() {
        let start = Instant::now();
        let mut book: CrossfadeBook<()> = CrossfadeBook::default();
        assert_eq!(book.offered(0, start), None, "nothing asked");
        book.ask(FADE, start);
        assert_eq!(book.offered(0, start + millis(10)), Some((1, FADE)));
        assert_eq!(book.offered(1, start + millis(10)), None, "taken already");
        assert_eq!(book.offered(0, start + REQUEST_LIFETIME + millis(1)), None, "drawn too late: at once");
        book.ask(FADE, start + millis(500));
        assert_eq!(book.offered(1, start + millis(510)), Some((2, FADE)), "the next switch fades again");
    }

    #[test]
    fn a_surface_that_opens_after_the_request_takes_no_fade_and_one_showing_before_it_does() {
        let start = Instant::now();
        let mut book: CrossfadeBook<()> = CrossfadeBook::default();
        let mut showing = SurfaceCrossfade::default();
        let mut opening = SurfaceCrossfade::default();
        book.ask(FADE, start);
        opening.opened();
        assert_eq!(opening.offered(&book, start + millis(10)), None, "opened after the request");
        assert_eq!(showing.offered(&book, start + millis(10)), Some((1, FADE)), "showing before it");
        book.ask(FADE, start + millis(500));
        assert_eq!(opening.offered(&book, start + millis(510)), Some((2, FADE)), "the next switch fades it");
    }

    #[test]
    fn a_fading_visual_is_released_once_its_fade_has_run_and_not_before() {
        let start = Instant::now();
        let mut book = CrossfadeBook::default();
        book.ask(FADE, start);
        let ends = start + FADE.duration + COMMIT_SLACK;
        book.hold("old frame", ends);
        let (released, wait) = book.release_ended(start + millis(50));
        assert!(released.is_empty(), "still fading");
        assert!(wait.is_some_and(|wait| wait > Duration::ZERO));
        let late = start + REQUEST_LIFETIME + FADE.duration + COMMIT_SLACK;
        let (released, wait) = book.release_ended(late);
        assert_eq!((released, wait), (vec!["old frame"], None), "released, nothing left to wait for");
        assert_eq!(book.release_ended(late + millis(1)), (Vec::new(), None), "released once");
    }

    #[test]
    fn the_wait_covers_a_frame_that_can_still_take_the_fade() {
        let start = Instant::now();
        let mut book: CrossfadeBook<()> = CrossfadeBook::default();
        book.ask(FADE, start);
        let (_, wait) = book.release_ended(start);
        assert_eq!(wait, Some(REQUEST_LIFETIME + FADE.duration + COMMIT_SLACK));
    }

    #[test]
    fn a_lost_device_releases_what_it_held_and_a_rebuilt_one_starts_empty() {
        let start = Instant::now();
        let frame = Rc::new(());
        let mut lost = CrossfadeBook::default();
        lost.ask(FADE, start);
        lost.hold(Rc::clone(&frame), start + millis(200));
        assert_eq!(Rc::strong_count(&frame), 2);
        drop(lost);
        assert_eq!(Rc::strong_count(&frame), 1, "released with the device");
        let mut rebuilt: CrossfadeBook<Rc<()>> = CrossfadeBook::default();
        assert_eq!(rebuilt.offered(0, start), None, "a rebind fades nothing");
        assert_eq!(rebuilt.release_ended(start), (Vec::new(), None));
        rebuilt.ask(FADE, start);
        assert_eq!(rebuilt.offered(0, start), Some((1, FADE)), "a rebound surface takes the next switch's fade");
    }
}
