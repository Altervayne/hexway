//! One frame of a bar: on glass when its window may have it, else on the
//! ground of its form, as every bar is drawn when no glass is asked for. How
//! a window that shows takes its glass and loses it is in `glass::stand`.

// -- Std Imports --
use std::rc::Rc;
use std::time::Instant;

// -- Crate Imports --
use super::bar_instance::BarInstance;
use super::shelf::LentGround;
use crate::error::Error;
use crate::render::theme::{GlassBar, Palette};
use crate::render::{DpiScale, GlassStudio, MotionScale, RenderDevice, SurfaceOpacity};
use crate::ui::BarPainter;

/// What a bar draws with.
#[derive(Clone, Copy)]
pub(super) struct BarColours<'a> {
    /// Its opaque palette.
    pub(super) palette: &'a Palette,
    /// The look on glass and what the window's glass comes from, while the
    /// bar may have any.
    pub(super) glass: Option<(&'a Rc<GlassBar>, &'a GlassStudio)>,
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
        let on = match self.lent {
            Some(ground) => ground == LentGround::Glass,
            None => colours.glass.is_some() && self.shows_glass(begun),
        };
        let mut drawn = self.draw_on(on, render_device, colours, motion_scale);
        if drawn.is_ok() {
            // On a ground lent to it, its own window has no glass.
            drawn = match colours.glass.filter(|_| self.lent.is_none()) {
                Some((_, studio)) if self.glass.place(&mut self.surface, studio, &self.bar.glass_plates(), (on, begun)) => Ok(()),
                Some(_) if on => self.draw_on(false, render_device, colours, motion_scale),
                Some(_) => Ok(()),
                None => self.glass.take_away(&mut self.surface).map_err(Error::from),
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

    /// Stand on the ground `lent`, or on its own. Returns whether that is new.
    pub(super) fn lend_ground(&mut self, lent: Option<LentGround>) -> bool {
        self.bar.set_ground_lent(lent.is_some());
        std::mem::replace(&mut self.lent, lent) != lent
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
        self.surface.set_opacity(if on || self.lent.is_some() { SurfaceOpacity::Translucent } else { self.spec.opacity() })?;
        self.bar.set_glass(look.cloned());
        let mut painter = BarPainter { bar: &mut self.bar, palette, scale: DpiScale::from_dots_per_inch(self.dpi) };
        self.surface.draw_with_layers(render_device, palette.surface_base, motion_scale, &mut painter)?;
        Ok(())
    }

    /// Whether a frame drawn at `now` would show otherwise than the last on a
    /// bar with glass.
    pub(super) fn lags_on_glass(&self, now: Instant) -> bool {
        self.glass.lags(now) || self.bar.magnify_lags() || self.bar.steps_run()
    }

    /// When its last frame failed, if it did.
    pub(super) fn frame_failed(&self) -> Option<Instant> {
        self.glass.failed
    }

    /// Whether glass was put under an opaque frame and none was drawn on it
    /// yet.
    pub(super) fn waits_for_glass(&self) -> bool {
        self.glass.waits()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    #[test]
    fn the_glass_goes_after_the_opaque_frame_and_comes_in_the_handler_of_its_own() {
        let source = include_str!("bar_frame.rs");
        let draw = &source[source.find("pub(super) fn draw(").expect("the function")..];
        let place = |text: &str| draw.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(place("self.draw_on(on") < place("self.glass.place(") && place("self.draw_on(on") < place("self.glass.take_away("));
        assert!(place("self.glass.place(") < place("self.follow_rest_region()"), "nothing slow between the two commits");
    }
}
