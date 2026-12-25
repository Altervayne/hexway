//! One frame of a bar: on glass when its window may have it, else on the
//! ground of its form, as every bar is drawn when no glass is asked for.
//!
//! A window that shows something takes glass in two frames. The first draws
//! it opaque as before and puts the glass under it, unseen; the second, once
//! the glass has been composed, draws it on glass. A window with nothing on
//! screen draws on glass at once. Losing it is one frame: the opaque frame
//! covers the glass before the glass is gone.

// -- Std Imports --
use std::rc::Rc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::bar_instance::BarInstance;
use crate::error::Error;
use crate::render::theme::{GlassBar, Palette};
use crate::render::{DpiScale, GlassBlur, GlassStudio, MotionScale, RenderDevice, SurfaceOpacity};
use crate::ui::BarPainter;

/// The blur behind a bar, its colours left as they are.
const BLUR: GlassBlur = GlassBlur { deviation: 30.0, saturation: 1.0 };

/// How long glass put under a window that shows takes to be composed: two
/// frames of a 60 Hz screen.
const SETTLE: Duration = Duration::from_millis(34);

/// What a bar draws with.
#[derive(Clone, Copy)]
pub(super) struct BarColours<'a> {
    /// Its opaque palette.
    pub(super) palette: &'a Palette,
    /// The look on glass and what the window's glass comes from, while the
    /// bar may have any.
    pub(super) glass: Option<(&'a Rc<GlassBar>, &'a GlassStudio)>,
}

/// How a bar's window stands with its glass.
#[derive(Debug, Default)]
pub(super) struct BarGlass {
    /// When the glass under an opaque frame will have been composed.
    settles: Option<Instant>,
    /// A frame is owed to the next composed one.
    pub(super) owed: bool,
    /// When the last frame failed, if it did.
    failed: Option<Instant>,
}

impl BarGlass {
    /// Whether a frame begun at `now` is drawn on glass, which `stands` under
    /// a window that is `seen`: only glass that has been composed, but at once
    /// where nothing shows.
    fn shows(&self, now: Instant, stands: bool, seen: bool) -> bool {
        !seen || (stands && self.settles.is_none_or(|settles| now >= settles))
    }
}

impl BarInstance {
    /// Draw a frame and commit it, its glass placed where the frame drew its
    /// plates in the same handler.
    pub(super) fn draw(
        &mut self,
        render_device: &RenderDevice,
        colours: BarColours<'_>,
        motion_scale: MotionScale,
    ) -> Result<(), Error> {
        let begun = Instant::now();
        self.bar.follow_motion(motion_scale);
        self.glass.owed = false;
        let on = colours.glass.is_some() && self.shows_glass(begun);
        let mut drawn = self.draw_on(on, render_device, colours, motion_scale);
        if drawn.is_ok() {
            drawn = match colours.glass {
                Some((_, studio)) if self.place_glass(studio, on, begun) => Ok(()),
                Some(_) if on => self.draw_on(false, render_device, colours, motion_scale),
                Some(_) => Ok(()),
                None => self.drop_glass(),
            };
        }
        let over = Instant::now();
        self.bar.magnify_framed(begun, over);
        self.glass.failed = drawn.is_err().then_some(over);
        self.repaint_owed = drawn.is_err();
        drawn?;
        self.arm_breath_end();
        self.arm_group_timer();
        self.arm_magnify_timer();
        self.follow_rest_region();
        Ok(())
    }

    fn shows_glass(&self, now: Instant) -> bool {
        self.glass.shows(now, self.surface.has_glass(), self.surface.is_seen())
    }

    /// Draw one frame `on` glass or not, and commit it.
    fn draw_on(
        &mut self,
        on: bool,
        render_device: &RenderDevice,
        colours: BarColours<'_>,
        motion_scale: MotionScale,
    ) -> Result<(), Error> {
        let look = colours.glass.map(|(look, _)| look).filter(|_| on);
        let palette = look.map_or(colours.palette, |look| if self.spec.ui_spec().is_dock() { &look.dock } else { &look.bar });
        self.surface.set_opacity(if on { SurfaceOpacity::Translucent } else { self.spec.opacity() })?;
        self.bar.set_glass(look.cloned());
        let mut painter = BarPainter { bar: &mut self.bar, palette, scale: DpiScale::from_dots_per_inch(self.dpi) };
        self.surface.draw_with_layers(render_device, palette.surface_base, motion_scale, &mut painter)?;
        Ok(())
    }

    /// Put glass under the plates the frame drew. Returns whether it stands.
    fn place_glass(&mut self, studio: &GlassStudio, on: bool, begun: Instant) -> bool {
        let stood = self.surface.has_glass();
        let Ok(moved) = self.surface.set_glass(studio, &self.bar.glass_plates(), BLUR) else {
            // The studio has told; the next frame it asks for is opaque.
            self.glass.settles = None;
            return false;
        };
        if on {
            self.glass.settles = None;
        } else if !stood {
            self.glass.settles = Some(begun + SETTLE);
        }
        // The frame is committed already; a slide's place, its end included,
        // is not.
        !moved || self.surface.commit().is_ok()
    }

    /// Take the glass from under an opaque frame, if there is any.
    fn drop_glass(&mut self) -> Result<(), Error> {
        self.glass.settles = None;
        if self.surface.has_glass() {
            self.surface.clear_glass()?;
            self.surface.commit()?;
        }
        Ok(())
    }

    /// Whether a frame drawn at `now` would show otherwise than the last on a
    /// bar with glass.
    pub(super) fn lags_on_glass(&self, now: Instant) -> bool {
        self.glass.owed || self.glass.settles.is_some_and(|settles| now >= settles) || self.bar.magnify_lags() || self.bar.steps_run()
    }

    /// When its last frame failed, if it did.
    pub(super) fn frame_failed(&self) -> Option<Instant> {
        self.glass.failed
    }

    /// Whether glass was put under an opaque frame and none was drawn on it
    /// yet.
    pub(super) fn waits_for_glass(&self) -> bool {
        self.glass.settles.is_some()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarGlass, SETTLE};
    use std::time::Instant;

    #[test]
    fn a_window_that_shows_waits_for_composed_glass_and_one_that_does_not_never_shows_opaque_first() {
        let now = Instant::now();
        let bare = BarGlass::default();
        assert!(!bare.shows(now, false, true), "no glass under it yet: opaque");
        assert!(bare.shows(now, true, true), "glass that has stood");
        assert!(bare.shows(now, false, false) && bare.shows(now, true, false), "nothing on screen to flash");
        let given = BarGlass { settles: Some(now + SETTLE), ..BarGlass::default() };
        assert!(!given.shows(now, true, true) && given.shows(now + SETTLE, true, true), "two frames after it was given");
    }

    #[test]
    fn the_glass_goes_after_the_opaque_frame_and_comes_in_the_handler_of_its_own() {
        let source = include_str!("bar_frame.rs");
        let draw = &source[source.find("pub(super) fn draw(").expect("the function")..];
        let place = |text: &str| draw.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(place("self.draw_on(on") < place("self.place_glass(") && place("self.draw_on(on") < place("self.drop_glass()"));
        assert!(place("self.place_glass(") < place("self.follow_rest_region()"), "nothing slow between the two commits");
        assert!(draw.contains("!moved || self.surface.commit().is_ok()"), "a slide set by the glass's call is committed, over or not");
    }
}
