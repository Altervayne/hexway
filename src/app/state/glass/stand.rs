//! How one window stands with its glass, and a frame of it: on glass when it
//! may have it, else on an opaque ground, as every window is drawn when no
//! glass is asked for.
//!
//! A window that shows something takes glass in two frames. The first draws
//! it opaque as before and puts the glass under it, unseen; the second, once
//! the glass has been composed, draws it on glass. A window with nothing on
//! screen draws on glass at once. Losing it is one frame: the opaque frame
//! covers the glass before the glass is gone.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::bar_steps::is_failing;
use crate::render::{Error as RenderError, GlassBlur, GlassPlate, GlassStudio, WindowSurface};

/// The blur behind a window, its colours left as they are.
const BLUR: GlassBlur = GlassBlur { deviation: 30.0, saturation: 1.0 };

/// How long glass put under a window that shows takes to be composed: two
/// frames of a 60 Hz screen.
pub(super) const SETTLE: Duration = Duration::from_millis(34);

/// What a stand asks of its window.
pub(in crate::app::state) trait GlassWindow {
    /// What its glass comes from.
    type Studio;

    fn has_glass(&self) -> bool;
    /// Put glass under it or move what it has. Returns whether a commit is
    /// still owed.
    fn put_glass(&mut self, studio: &Self::Studio, plates: &[GlassPlate]) -> Result<bool, RenderError>;
    fn take_glass(&mut self) -> Result<(), RenderError>;
    fn commit(&mut self) -> Result<(), RenderError>;
    /// Have an arrival start with its next step, and commit it so.
    fn hold_arrival(&mut self) -> Result<(), RenderError>;
}

impl GlassWindow for WindowSurface {
    type Studio = GlassStudio;

    fn has_glass(&self) -> bool {
        WindowSurface::has_glass(self)
    }

    fn put_glass(&mut self, studio: &GlassStudio, plates: &[GlassPlate]) -> Result<bool, RenderError> {
        self.set_glass(studio, plates, BLUR)
    }

    fn take_glass(&mut self) -> Result<(), RenderError> {
        self.clear_glass()
    }

    fn commit(&mut self) -> Result<(), RenderError> {
        WindowSurface::commit(self)
    }

    fn hold_arrival(&mut self) -> Result<(), RenderError> {
        WindowSurface::hold_arrival(self)
    }
}

/// How a window stands with its glass.
#[derive(Debug, Default)]
pub(in crate::app::state) struct GlassStand {
    /// When the glass under an opaque frame will have been composed.
    settles: Option<Instant>,
    /// The last frame was drawn on glass.
    drawn_on: bool,
    /// A panel has drawn and not hidden since: it shows, on its way out and
    /// turning back as well.
    up: bool,
    /// A frame is owed to the next composed one.
    pub(in crate::app::state) owed: bool,
    /// When the last frame failed, if it did.
    pub(in crate::app::state) failed: Option<Instant>,
    /// The last step of its motion failed: it may stand anywhere, unseen too,
    /// so its next frame is solid and it stays so until it hides.
    stuck: bool,
}

impl GlassStand {
    /// That of a window which comes in where something of ours shows already:
    /// it draws opaque until the glass under it has been composed.
    pub(in crate::app::state) fn over_something_shown() -> GlassStand {
        GlassStand { up: true, ..GlassStand::default() }
    }

    /// Whether a frame begun at `now` is drawn on glass, which `stands` under
    /// a window that is `seen`: only glass that has been composed, but at once
    /// where nothing shows.
    pub(in crate::app::state) fn shows(&self, now: Instant, stands: bool, seen: bool) -> bool {
        !seen || (stands && self.settles.is_none_or(|settles| now >= settles))
    }

    /// Put glass under the `plates` of a frame begun at `begun` and drawn `on`
    /// glass or not. Returns whether it stands.
    pub(in crate::app::state) fn place<W: GlassWindow>(
        &mut self,
        surface: &mut W,
        studio: &W::Studio,
        plates: &[GlassPlate],
        (on, begun): (bool, Instant),
    ) -> bool {
        let stood = surface.has_glass();
        let Ok(moved) = surface.put_glass(studio, plates) else {
            // The studio has told; the next frame it asks for is opaque.
            self.settles = None;
            return false;
        };
        if on {
            self.settles = None;
        } else if !stood {
            self.settles = Some(begun + SETTLE);
        }
        // The frame is committed already; a slide's place, its end included,
        // is not.
        !moved || surface.commit().is_ok()
    }

    /// Take the glass from under an opaque frame, if there is any.
    pub(in crate::app::state) fn take_away(&mut self, surface: &mut impl GlassWindow) -> Result<(), RenderError> {
        self.settles = None;
        if surface.has_glass() {
            surface.take_glass()?;
            surface.commit()?;
        }
        Ok(())
    }

    /// Draw a frame of a panel's window, on the glass `studio` gives or,
    /// without one, opaque. `frame` sizes, draws and commits it, on glass or
    /// not as it is told, and says where its glass goes.
    pub(in crate::app::state) fn draw<W: GlassWindow>(
        &mut self,
        surface: &mut W,
        studio: Option<&W::Studio>,
        mut frame: impl FnMut(&mut W, bool) -> Result<GlassPlate, RenderError>,
    ) -> Result<(), RenderError> {
        let begun = Instant::now();
        self.owed = false;
        let studio = studio.filter(|_| !self.stuck);
        self.drawn_on = studio.is_some() && self.shows(begun, surface.has_glass(), self.up);
        let mut drawn = frame(surface, self.drawn_on);
        if let (Ok(plate), Some(studio)) = (&drawn, studio) {
            let stands = self.place(surface, studio, &[*plate], (self.drawn_on, begun));
            if !stands && self.drawn_on {
                self.drawn_on = false;
                drawn = frame(surface, false);
            }
            if stands && !self.up {
                drawn = drawn.and_then(|plate| surface.hold_arrival().map(|()| plate));
            }
        }
        let drawn = drawn.and_then(|_| if studio.is_none() { self.take_away(surface) } else { Ok(()) });
        self.up |= drawn.is_ok();
        self.failed = drawn.is_err().then(Instant::now);
        drawn
    }

    /// A step of its motion at `now` went well or not. One that did not is
    /// for the clock to see to, as a failed frame is.
    pub(super) fn stepped(&mut self, well: bool, now: Instant) {
        if self.stuck || !well {
            self.failed = (!well).then_some(now);
        }
        self.stuck = !well;
    }

    /// The window went away: its glass goes with it, and its next opening
    /// starts anew. Lands with the next commit.
    pub(in crate::app::state) fn put_away(&mut self, surface: &mut impl GlassWindow) -> Result<(), RenderError> {
        *self = GlassStand::default();
        surface.take_glass()
    }

    /// Whether the clock's tick at `now` draws again a panel that is `held`
    /// to its glass: only one whose last frame failed a while ago.
    pub(super) fn retries(&self, now: Instant, held: bool) -> bool {
        held && self.failed.is_some() && !is_failing(self.failed, now)
    }

    /// Whether the last frame was drawn on glass.
    pub(in crate::app::state) fn is_drawn_on(&self) -> bool {
        self.drawn_on
    }

    /// Whether glass was put under an opaque frame and none was drawn on it
    /// yet.
    pub(in crate::app::state) fn waits(&self) -> bool {
        self.settles.is_some()
    }

    /// Whether a frame drawn at `now` would show otherwise than the last.
    pub(in crate::app::state) fn lags(&self, now: Instant) -> bool {
        self.owed || self.settles.is_some_and(|settles| now >= settles)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GlassStand, GlassWindow, SETTLE};
    use crate::render::{Error as RenderError, GlassCorners, GlassPlate, LogicalRect};
    use std::time::{Duration, Instant};

    #[test]
    fn a_window_that_shows_waits_for_composed_glass_and_one_that_does_not_never_shows_opaque_first() {
        let now = Instant::now();
        let bare = GlassStand::default();
        assert!(!bare.shows(now, false, true), "no glass under it yet: opaque");
        assert!(bare.shows(now, true, true), "glass that has stood");
        assert!(bare.shows(now, false, false) && bare.shows(now, true, false), "nothing on screen to flash");
        let given = GlassStand { settles: Some(now + SETTLE), ..GlassStand::default() };
        assert!(!given.shows(now, true, true) && given.shows(now + SETTLE, true, true), "two frames after it was given");
        assert!(given.waits() && !given.lags(now) && given.lags(now + SETTLE), "a frame on it is due then, and not before");
    }

    /// A window that tells what is asked of it, the next answers of its glass
    /// set beforehand.
    #[derive(Default)]
    struct Pane {
        glass: bool,
        refuses: bool,
        owes_commit: bool,
        said: Vec<&'static str>,
    }

    impl GlassWindow for Pane {
        type Studio = ();

        fn has_glass(&self) -> bool {
            self.glass
        }

        fn put_glass(&mut self, (): &(), plates: &[GlassPlate]) -> Result<bool, RenderError> {
            assert_eq!(plates, [PLATE]);
            self.glass = !self.refuses;
            self.said.push(if self.refuses { "refused" } else { "glass" });
            if self.refuses { Err(RenderError::GlassFailed(1)) } else { Ok(self.owes_commit) }
        }

        fn take_glass(&mut self) -> Result<(), RenderError> {
            self.glass = false;
            self.said.push("taken");
            Ok(())
        }

        fn commit(&mut self) -> Result<(), RenderError> {
            self.said.push("commit");
            Ok(())
        }

        fn hold_arrival(&mut self) -> Result<(), RenderError> {
            self.said.push("held");
            Ok(())
        }
    }

    const PLATE: GlassPlate =
        GlassPlate::over(LogicalRect { left: 8.0, top: 8.0, right: 90.0, bottom: 40.0 }, GlassCorners::SQUARE);

    /// A frame of `stand`, and what was asked of `pane` for it.
    fn framed(stand: &mut GlassStand, pane: &mut Pane, may: bool) -> Vec<&'static str> {
        pane.said.clear();
        let drawn = stand.draw(pane, may.then_some(&()), |pane, on| {
            pane.said.push(if on { "on glass" } else { "opaque" });
            Ok(PLATE)
        });
        drawn.expect("a frame");
        std::mem::take(&mut pane.said)
    }

    #[test]
    fn a_panel_opens_on_its_glass_and_one_that_shows_takes_it_under_an_opaque_frame_first() {
        let (mut stand, mut pane) = (GlassStand::default(), Pane::default());
        assert_eq!(framed(&mut stand, &mut pane, true), ["on glass", "glass", "held"], "its arrival starts once the glass is placed");
        assert_eq!(framed(&mut stand, &mut pane, true), ["on glass", "glass"], "and once only");
        assert!(stand.is_drawn_on() && !stand.waits());
        let (mut stand, mut pane) = (GlassStand::default(), Pane::default());
        assert_eq!(framed(&mut stand, &mut pane, false), ["opaque"], "no glass is asked for, and nothing more is done");
        assert_eq!(framed(&mut stand, &mut pane, true), ["opaque", "glass"]);
        assert!(!stand.is_drawn_on() && stand.waits());
        assert_eq!(framed(&mut stand, &mut pane, true), ["opaque", "glass"], "drawn again before it was composed");
        std::thread::sleep(SETTLE);
        assert_eq!(framed(&mut stand, &mut pane, true), ["on glass", "glass"]);
        assert!(stand.is_drawn_on() && !stand.waits());
    }

    /// Its exit cancelled, it is still the window it was.
    #[test]
    fn a_panel_that_turns_back_while_it_leaves_still_shows_and_one_that_hid_opens_anew() {
        let (mut stand, mut pane) = (GlassStand::default(), Pane::default());
        framed(&mut stand, &mut pane, false);
        assert_eq!(framed(&mut stand, &mut pane, true)[0], "opaque");
        stand.put_away(&mut pane).expect("hidden");
        assert!(!pane.glass && !stand.is_drawn_on() && !stand.waits());
        assert_eq!(framed(&mut stand, &mut pane, true)[0], "on glass");
    }

    #[test]
    fn a_frame_on_glass_that_is_refused_is_drawn_again_opaque_at_once() {
        let (mut stand, mut pane) = (GlassStand::default(), Pane { refuses: true, ..Pane::default() });
        assert_eq!(framed(&mut stand, &mut pane, true), ["on glass", "refused", "opaque"]);
        assert!(!stand.is_drawn_on() && !stand.waits());
        assert_eq!(framed(&mut stand, &mut pane, true), ["opaque", "refused"], "it shows now, so no frame waits on an answer");
    }

    #[test]
    fn glass_is_taken_from_under_an_opaque_frame_once_and_never_before_it() {
        let (mut stand, mut pane) = (GlassStand::default(), Pane::default());
        framed(&mut stand, &mut pane, true);
        assert_eq!(framed(&mut stand, &mut pane, false), ["opaque", "taken", "commit"]);
        assert_eq!(framed(&mut stand, &mut pane, false), ["opaque"]);
    }

    #[test]
    fn a_slide_the_glass_was_placed_over_is_committed_and_nothing_else_is() {
        let (mut stand, mut pane) = (GlassStand::default(), Pane { owes_commit: true, ..Pane::default() });
        assert_eq!(framed(&mut stand, &mut pane, true), ["on glass", "glass", "commit", "held"]);
    }

    /// Its opacity may stand at nothing, and no composed frame asks for it.
    #[test]
    fn a_panel_whose_steps_all_fail_is_shown_solid_by_the_clock_until_it_hides() {
        let (mut stand, mut pane) = (GlassStand::default(), Pane::default());
        framed(&mut stand, &mut pane, true);
        let (now, tick) = (Instant::now(), Instant::now() + Duration::from_secs(1));
        stand.stepped(false, now);
        stand.stepped(true, now);
        assert!(!stand.retries(tick, true) && stand.is_drawn_on(), "one step missed is made good by the next");
        stand.stepped(false, now);
        assert!(!stand.retries(now, true) && stand.retries(tick, true));
        assert_eq!(framed(&mut stand, &mut pane, true), ["opaque", "taken", "commit"]);
        assert!(!stand.retries(tick, true));
        assert_eq!(framed(&mut stand, &mut pane, true), ["opaque"]);
        stand.put_away(&mut pane).expect("hidden");
        assert_eq!(framed(&mut stand, &mut pane, true)[0], "on glass");
    }

    #[test]
    fn a_failed_frame_is_drawn_again_by_the_clock_and_not_before_and_none_is_when_solid() {
        let (mut stand, mut pane) = (GlassStand::default(), Pane::default());
        framed(&mut stand, &mut pane, false);
        framed(&mut stand, &mut pane, true);
        assert!(!stand.retries(Instant::now(), true), "nothing failed");
        let failed = stand.draw(&mut pane, Some(&()), |_, _| Err(RenderError::SurfaceCreationFailed(1)));
        assert!(failed.is_err() && stand.waits(), "its glass is composed all the same");
        let (now, tick) = (Instant::now(), Instant::now() + Duration::from_secs(1));
        assert!(!stand.retries(now, true) && stand.retries(tick, true) && !stand.retries(tick, false));
        framed(&mut stand, &mut pane, true);
        assert!(!stand.retries(tick, true));
    }
}
