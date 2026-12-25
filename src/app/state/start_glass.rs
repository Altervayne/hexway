//! Start's frame, on glass when it may have it, and the shadow in the window
//! beneath it. Glass shows what lies under Start, its own shadow too, so the
//! shadow is cut out under the panel before the first frame on glass and made
//! whole after an opaque one: neither change is ever seen. The two windows
//! move together, so while Start steps with the composed frames its shadow is
//! set by hand to the same place in the same commit.

// -- Std Imports --
use std::rc::Rc;
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::glass::panel_glass;
use super::start_instance::StartInstance;
use crate::config::BarStyle;
use crate::error::Error;
use crate::render::theme::{GlassPanel, Palette};
use crate::render::{Color, Error as RenderError, GlassMotion, GlassStudio, LogicalRect, MotionScale, RenderDevice, WindowSurface};
use crate::ui::{Start, StartPainter, draw_start_shadow};

/// How Start's shadow stands with its glass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ShadowStand {
    /// Nothing of it lies under the panel.
    cut: bool,
    /// Its place was last set by hand, short of where it comes to rest.
    by_hand: bool,
}

/// Draw the shadow of the panel at `panel`, bitten where the notch bites
/// that, whole or `cut` out under it.
fn cast(
    surface: &mut WindowSurface,
    render_device: &RenderDevice,
    (palette, style): (&Palette, BarStyle),
    (start, panel): (&Start, LogicalRect),
    cut: bool,
) -> Result<(), RenderError> {
    let bite = start.notch_bite().map(|bite| LogicalRect {
        left: panel.left + bite.left,
        top: panel.top + bite.top,
        right: panel.left + bite.right,
        bottom: panel.top + bite.bottom,
    });
    let under = cut.then(|| start.flush_edge());
    surface.draw(render_device, Color::TRANSPARENT, |context| draw_start_shadow(context, palette, style, panel, (bite, under)))
}

impl StartInstance {
    /// Draw Start and its layers, on `glass` when it is given some and its
    /// style takes it.
    fn draw(
        &mut self,
        render_device: &RenderDevice,
        palette: &Palette,
        glass: Option<(&Rc<GlassPanel>, &GlassStudio)>,
        motion_scale: MotionScale,
    ) -> Result<(), Error> {
        let glass = glass.filter(|_| self.start.takes_glass());
        let (start, shadow_surface, shadow, panel) = (&mut self.start, &mut self.shadow_surface, &mut self.shadow, self.shadow_panel);
        // Only a Start of this style was ever on glass.
        let look = (palette, BarStyle::Premium);
        self.glass.draw(&mut self.surface, glass.map(|(_, studio)| studio), |surface, on| {
            start.set_glass(glass.filter(|_| on).map(|(look, _)| look.clone()));
            if on && !shadow.cut {
                cast(shadow_surface, render_device, look, (start, panel), true)?;
                shadow.cut = true;
            }
            let mut painter = StartPainter { start, palette };
            surface.draw_with_layers(render_device, palette.surface_base, motion_scale, &mut painter)?;
            Ok(start.glass_plate())
        })?;
        if shadow.cut && !self.glass.is_drawn_on() {
            cast(shadow_surface, render_device, look, (start, panel), false)?;
            shadow.cut = false;
        }
        if self.surface.arrival_is_held() && !shadow.by_hand {
            shadow.by_hand = true;
            shadow_surface.hold_arrival()?;
        }
        Ok(self.land_shadow()?)
    }

    /// Set Start and its shadow where their motion is at `now`.
    pub(super) fn step_presence(&mut self, now: Instant) -> Result<GlassMotion, RenderError> {
        self.shadow.by_hand = true;
        self.shadow_surface.place_presence(now)?;
        let motion = self.surface.step_presence(now)?;
        self.land_shadow()?;
        Ok(motion)
    }

    /// Set the shadow where it was going once Start has no step left to take:
    /// its slide is over, or its glass is lost and it stands there already.
    fn land_shadow(&mut self) -> Result<(), RenderError> {
        if self.shadow.by_hand && !self.surface.slide_is_owed() {
            self.shadow_surface.land_presence()?;
            self.shadow_surface.commit()?;
            self.shadow.by_hand = false;
        }
        Ok(())
    }

    /// Start hid: its glass goes, and its next opening starts anew. Lands
    /// with the next commit.
    pub(super) fn put_glass_away(&mut self) -> Result<(), RenderError> {
        self.shadow = ShadowStand::default();
        self.glass.put_away(&mut self.surface)
    }
}

impl AppState {
    /// Whether an opening Start is drawn on glass.
    pub(super) fn start_may_have_glass(&self) -> bool {
        self.start.start.takes_glass() && panel_glass(&self.settings, &self.glass).is_some()
    }

    /// Draw Start, and have it go on with its motion.
    pub(super) fn draw_start_frame(&mut self) -> Result<(), Error> {
        let stood = !self.glass.studio.has_failed();
        let glass = panel_glass(&self.settings, &self.glass);
        let drawn = self.start.draw(&self.render_device, &self.settings.palette, glass, self.motion_scale);
        self.after_panel_frame(stood);
        drawn
    }

    /// Draw the shadow beneath Start: whole, or cut out under the panel for
    /// one on glass, or about to open on it.
    pub(super) fn draw_start_shadow(&mut self) -> Result<(), Error> {
        let cut = if self.start.visible { self.start.shadow.cut } else { self.start_may_have_glass() };
        let look = (&self.settings.palette, self.settings.effective.look.start_style);
        let StartInstance { shadow_surface, start, shadow_panel, shadow, .. } = &mut self.start;
        cast(shadow_surface, &self.render_device, look, (start, *shadow_panel), cut)?;
        shadow.cut = cut;
        Ok(())
    }

    /// The window of Start's shadow asked to paint.
    pub(super) fn paint_start_shadow(&mut self) {
        if !self.start.visible {
            return;
        }
        if let Err(error) = self.draw_start_shadow() {
            self.note_render_failure("Start shadow draw failed", &error);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    /// Drawn the other way round, the panel would show its own shadow through
    /// it, or stand without one, for a frame.
    #[test]
    fn the_shadow_is_cut_before_the_frame_on_glass_and_made_whole_after_the_opaque_one() {
        let source = include_str!("start_glass.rs");
        let draw = &source[source.find("fn draw(").expect("the function")..];
        let place = |text: &str| draw.find(text).expect("a call");
        let frame = place("surface.draw_with_layers(");
        assert!(place("(start, panel), true)") < frame && frame < place("(start, panel), false)"));
        let open = include_str!("start_lifecycle.rs");
        let place = |text: &str| open.find(text).expect("a call");
        assert!(place(".draw_start_shadow()") < place("surface.set_presence(presence"), "while neither shows");
        assert!(place("surface.set_presence(presence") < place("self.draw_start_frame()"));
    }

    #[test]
    fn a_start_that_hides_gives_its_glass_back_with_the_commit_that_hides_it() {
        let source = include_str!("start_close.rs");
        let hide = &source[source.find("fn hide_start_now(").expect("the function")..];
        let place = |text: &str| hide.find(text).expect("a call");
        assert!(place("window.hide()") < place("put_glass_away()"));
        assert!(place("put_glass_away()") < place("surface.commit()"));
    }
}
