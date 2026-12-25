//! A window surface's glass: given, placed, taken away, and moved with the
//! window's presence. A window whose content is not on screen shows no glass
//! either, so none hangs there alone while a lost render device is replaced.
//! The glass itself needs nothing of that device and stays as it is.

// -- Std Imports --
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::IDCompositionDevice;

// -- Crate Imports --
use super::GlassStudio;
use super::layer::{Layer, PaneLook, PaneStand};
use super::plate::{GlassBlur, GlassPlate, PixelBlur, PlateFrame};
use super::studio::{GlassCompositor, Studio};
use crate::platform::WindowHandle;
use crate::render::presence::PresenceObjects;
use crate::render::surface::WindowSurface;
use crate::render::{Color, Error};

/// What a step of a window's presence came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassMotion {
    /// It still moves: step again at the next composed frame.
    Moving,
    Rested,
    /// The window's glass was lost. Its content stands where it was going,
    /// and has to be drawn again, solid.
    Lost,
}

/// The rest of the surface, as its glass follows it.
pub(super) struct Content<'a> {
    pub(super) device: &'a IDCompositionDevice,
    pub(super) presence: &'a mut PresenceObjects,
    pub(super) dpi: u32,
    /// Whether the window shows a frame.
    pub(super) shown: bool,
}

impl Content<'_> {
    fn stand_at(&self, now: Instant) -> PaneStand {
        let (opacity, offset) = self.presence.at(now, self.dpi);
        PaneStand { opacity: if self.shown { opacity } else { 0.0 }, offset }
    }

    /// Set the content as it is at `now`, and have `layer` know where it
    /// comes to rest, should the glass go before.
    fn place_over<C: GlassCompositor>(&self, layer: &Layer<C>, now: Instant) -> Result<(), Error> {
        let moves = !self.presence.remaining(now).is_zero();
        if layer.rest() != moves.then(|| self.presence.rest(self.dpi)) {
            layer.keep_landing(moves.then(|| self.presence.landing(self.device, self.dpi)));
        }
        self.presence.place(now, self.dpi)
    }
}

/// The glass under one window's content, or none.
pub(in crate::render) struct SurfaceGlass<C: GlassCompositor> {
    /// Kept once lost until the surface has said so or asked for another:
    /// a motion it was under is then still set by hand.
    layer: Option<Layer<C>>,
}

impl<C: GlassCompositor> SurfaceGlass<C> {
    pub(in crate::render) const fn none() -> SurfaceGlass<C> {
        SurfaceGlass { layer: None }
    }

    pub(in crate::render) fn stands(&self) -> bool {
        self.layer.as_ref().is_some_and(Layer::stands)
    }

    /// Whether the last step set the window somewhere short of its rest.
    fn owes_step(&self) -> bool {
        self.layer.as_ref().is_some_and(|layer| layer.stands() && layer.rest().is_some())
    }

    /// Give the glass, or place it, and set the content with it. Returns
    /// whether the content was still to be moved, if only to where a slide
    /// that is over ends: it then shows there with the next commit alone.
    fn set(
        &mut self,
        content: Content<'_>,
        studio: &Studio<C>,
        window: WindowHandle,
        blur: PixelBlur,
        frames: Vec<PlateFrame>,
    ) -> Result<bool, Error> {
        let now = Instant::now();
        let look = PaneLook { blur, frames, stand: content.stand_at(now) };
        let before = self.layer.take();
        let by_hand = before.is_some();
        let moves = before.as_ref().is_some_and(|layer| layer.rest().is_some()) || !content.presence.remaining(now).is_zero();
        let set = match before.filter(Layer::stands) {
            Some(mut layer) => layer.follow(look).map(|()| layer),
            None => studio.layer(window, look),
        };
        match set {
            Ok(layer) => {
                // The content at the same instant as the glass; a motion its
                // own compositor was playing goes on by hand.
                content.place_over(self.layer.insert(layer), now)?;
                Ok(moves)
            }
            Err(error) => {
                if by_hand {
                    content.presence.land(content.dpi)?;
                }
                Err(error)
            }
        }
    }

    fn clear(&mut self, content: Content<'_>) -> Result<(), Error> {
        if self.layer.take().is_some() { content.presence.land(content.dpi) } else { Ok(()) }
    }

    /// Forget glass that was lost: the content stands where it was going, and
    /// its next motion is its compositor's own.
    fn forget_lost(&mut self, content: Content<'_>) -> Result<(), Error> {
        if self.stands() { Ok(()) } else { self.clear(content) }
    }

    /// Put the content and the glass where the presence is at `now`. Returns
    /// false when the glass is lost; the content has then landed, for nothing
    /// would step it further.
    fn follow(&mut self, content: Content<'_>, now: Instant) -> Result<bool, Error> {
        let Some(layer) = &mut self.layer else {
            return Ok(true);
        };
        let stands = layer.stand(content.stand_at(now)).is_ok();
        if stands { content.place_over(layer, now)? } else { content.presence.land(content.dpi)? }
        Ok(stands)
    }

    fn step(&mut self, content: Content<'_>, now: Instant) -> Result<GlassMotion, Error> {
        if self.layer.is_none() {
            return Ok(GlassMotion::Rested);
        }
        content.presence.begin(now);
        let rested = content.presence.remaining(now).is_zero();
        if !self.follow(content, now)? {
            self.layer = None;
            return Ok(GlassMotion::Lost);
        }
        Ok(if rested { GlassMotion::Rested } else { GlassMotion::Moving })
    }

    /// Hide the glass where it is, until the window shows a frame again.
    fn cloak(&mut self, content: Content<'_>) {
        let hidden = Content { shown: false, ..content };
        if let Some(layer) = &mut self.layer {
            // A refusal is a loss, which the studio tells.
            let _ = layer.stand(hidden.stand_at(Instant::now()));
            layer.keep_landing(None);
        }
    }
}

impl WindowSurface {
    /// Give the window glass at `plates`, or place the glass it has there.
    /// They must not overlap: where two do, the blur shows twice. The surface
    /// must be translucent, or its ground hides the glass. Lands with the
    /// frame drawn in the same handler. Returns whether it moved the content
    /// too, which shows with the next commit. After an error the window has no
    /// glass, and a motion it was under has landed.
    pub fn set_glass(&mut self, studio: &GlassStudio, plates: &[GlassPlate], blur: GlassBlur) -> Result<bool, Error> {
        let (dpi, size) = self.scale_and_size();
        let (blur, origin, window) = (blur.at(dpi), self.content_origin(), self.window());
        let frames = plates.iter().map(|plate| plate.frame(blur, origin, dpi, size)).collect();
        let (glass, content) = self.glass_and_content();
        glass.set(content, studio, window, blur, frames)
    }

    /// Take the window's glass away. A motion under way lands at once. Lands
    /// with the next commit.
    pub fn clear_glass(&mut self) -> Result<(), Error> {
        let (glass, content) = self.glass_and_content();
        glass.clear(content)
    }

    /// Whether anything of the window shows now: a frame, at any opacity.
    pub fn is_seen(&self) -> bool {
        self.shown.is_some() && self.presence.at(Instant::now(), self.dpi).0 > 0.0
    }

    /// Whether the window has glass under its content now.
    pub fn has_glass(&self) -> bool {
        self.glass.stands()
    }

    /// Whether the content and the glass still have a step to take: from the
    /// start of a motion until the step that sets them where it ends.
    pub fn slide_is_owed(&self) -> bool {
        self.glass.owes_step()
    }

    /// `tint` as this window draws it now: itself over glass, opaque without.
    #[expect(dead_code, reason = "every window that draws on glass brings a tint of its own")]
    pub fn glass_tint(&self, tint: Color) -> Color {
        tint_over(self.has_glass(), tint)
    }

    /// Set the window's presence as it is at `now` on the content and the
    /// glass alike, and commit. A window without glass moves by itself, so
    /// this does nothing there.
    pub fn step_presence(&mut self, now: Instant) -> Result<GlassMotion, Error> {
        if self.glass.layer.is_none() {
            return Ok(GlassMotion::Rested);
        }
        let (glass, content) = self.glass_and_content();
        let motion = glass.step(content, now)?;
        self.commit()?;
        Ok(motion)
    }

    /// Put the content and the glass where the presence is now. A loss is
    /// told by the studio, and by the next step.
    pub(in crate::render) fn follow_presence(&mut self) -> Result<(), Error> {
        let (glass, content) = self.glass_and_content();
        glass.follow(content, Instant::now()).map(drop)
    }

    pub(in crate::render) fn forget_lost_glass(&mut self) -> Result<(), Error> {
        let (glass, content) = self.glass_and_content();
        glass.forget_lost(content)
    }

    /// Hide the glass until the window shows a frame again.
    pub(in crate::render) fn cloak_glass(&mut self) {
        let (glass, content) = self.glass_and_content();
        glass.cloak(content);
    }

    fn glass_and_content(&mut self) -> (&mut super::WindowGlass, Content<'_>) {
        let content = Content {
            device: &self.composition_device,
            presence: &mut self.presence,
            dpi: self.dpi,
            shown: self.shown.is_some(),
        };
        (&mut self.glass, content)
    }
}

fn tint_over(glass: bool, tint: Color) -> Color {
    if glass { tint } else { Color { alpha: 1.0, ..tint } }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::fake::{FakeCompositor, Record, look, record, window};
    use super::super::studio::Studio;
    use super::{Content, GlassMotion, SurfaceGlass, tint_over};
    use crate::line_cap::rust_files_under;
    use crate::render::presence::PresenceObjects;
    use crate::render::{Color, Easing, Error, LogicalPoint, MotionScale, Presence, RenderDevice, Timing};
    use std::path::Path;
    use std::time::{Duration, Instant};

    const LEAVE: Presence = Presence::LeaveTo {
        offset: LogicalPoint { x: 0.0, y: 40.0 },
        timing: Timing::new(60_000, Easing::Accelerate),
    };

    /// A surface's glass and what it follows, on no window.
    struct Stage {
        device: RenderDevice,
        presence: PresenceObjects,
        shown: bool,
        studio: Studio<FakeCompositor>,
        glass: SurfaceGlass<FakeCompositor>,
    }

    fn stage() -> (Record, Stage) {
        let record = record();
        let device = RenderDevice::new().expect("a render device");
        // SAFETY: a visual of this thread's composition device.
        let root = unsafe { device.composition_device().CreateVisual() }.expect("a visual");
        let presence = PresenceObjects::attach(device.composition_device(), &root, true).expect("a presence");
        (record, Stage { device, presence, shown: true, studio: Studio::default(), glass: SurfaceGlass::none() })
    }

    impl Stage {
        fn parts(&mut self) -> (&mut SurfaceGlass<FakeCompositor>, Content<'_>) {
            let device = self.device.composition_device();
            (&mut self.glass, Content { device, presence: &mut self.presence, dpi: 96, shown: self.shown })
        }

        fn set(&mut self, left: i32) -> Result<bool, Error> {
            let (look, studio) = (look(left), self.studio.clone());
            let (glass, content) = self.parts();
            glass.set(content, &studio, window(1), look.blur, look.frames)
        }

        fn step(&mut self, now: Instant) -> GlassMotion {
            let (glass, content) = self.parts();
            glass.step(content, now).expect("a step")
        }

        fn leave(&mut self) {
            let by_hand = self.glass.stands();
            let device = self.device.composition_device();
            self.presence.set(device, LEAVE, 96, MotionScale::Full, by_hand).expect("leaving");
        }
    }

    #[test]
    fn glass_is_given_once_then_placed_and_a_motion_steps_it_to_its_end() {
        let (record, mut stage) = stage();
        stage.set(0).expect("glass");
        stage.set(5).expect("placed");
        assert_eq!((record.started(), record.panes(), record.sprites()), (1, 1, 1));
        stage.leave();
        let now = Instant::now();
        assert_eq!(stage.step(now), GlassMotion::Moving);
        assert!(stage.glass.owes_step());
        record.forget();
        assert_eq!(stage.step(now + Duration::from_secs(120)), GlassMotion::Rested);
        assert_eq!(record.calls(), ["fade 0", "shift 0 40"]);
        assert!(!stage.glass.owes_step(), "over once it is set where it ends, not once its time is");
    }

    #[test]
    fn a_frame_drawn_once_a_slide_is_over_says_it_set_the_content_where_no_step_did() {
        let (record, mut stage) = stage();
        assert!(!stage.set(0).expect("glass"), "nothing moves");
        let device = stage.device.composition_device();
        let leave = Presence::LeaveTo { offset: LogicalPoint { x: 0.0, y: 40.0 }, timing: Timing::new(20, Easing::Accelerate) };
        stage.presence.set(device, leave, 96, MotionScale::Full, true).expect("leaving");
        let (glass, content) = stage.parts();
        glass.follow(content, Instant::now()).expect("placed");
        assert!(stage.set(1).expect("placed"), "in the middle of it");
        // The handler runs on past the slide's end before any composed frame.
        std::thread::sleep(Duration::from_millis(40));
        assert!(stage.presence.remaining(Instant::now()).is_zero() && stage.glass.owes_step());
        record.forget();
        assert!(stage.set(2).expect("placed"), "its end is set, and shows with a commit only");
        assert!(record.calls().iter().any(|call| call == "shift 0 40"), "{:?}", record.calls());
        assert!(!stage.glass.owes_step(), "and no step comes to commit it");
        assert!(!stage.set(3).expect("placed"), "at rest again");
    }

    #[test]
    fn a_leave_cut_short_comes_back_from_where_it_is_with_its_glass_and_owes_steps_to_the_end() {
        let (record, mut stage) = stage();
        stage.set(0).expect("glass");
        stage.leave();
        let now = Instant::now();
        assert_eq!(stage.step(now + Duration::from_secs(30)), GlassMotion::Moving);
        record.forget();
        let show = Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 40.0 }, timing: Timing::new(60_000, Easing::Decelerate) };
        stage.presence.set(stage.device.composition_device(), show, 96, MotionScale::Full, true).expect("back");
        assert!(stage.glass.owes_step(), "still on its way");
        assert_eq!(stage.step(Instant::now() + Duration::from_secs(120)), GlassMotion::Rested);
        assert_eq!(record.calls(), ["fade 1", "shift 0 0"]);
        assert!(!stage.glass.owes_step());
    }

    #[test]
    fn a_window_put_away_at_once_takes_its_glass_along_and_a_frame_drawn_there_shows_none() {
        let (record, mut stage) = stage();
        stage.set(0).expect("glass");
        record.forget();
        stage.presence.set(stage.device.composition_device(), LEAVE, 96, MotionScale::Off, true).expect("away");
        let (glass, content) = stage.parts();
        glass.follow(content, Instant::now()).expect("placed");
        assert_eq!(record.calls(), ["fade 0"], "it goes where it stands");
        assert!(!stage.glass.owes_step(), "no step is left to take");
        stage.set(5).expect("a new frame's plate");
        assert!(!record.calls().iter().any(|call| call == "fade 1"), "{:?}", record.calls());
        assert!(!stage.glass.owes_step());
    }

    #[test]
    fn glass_lost_under_a_motion_lands_the_content_and_is_said_once() {
        let (record, mut stage) = stage();
        stage.set(0).expect("glass");
        stage.leave();
        record.break_running();
        assert_eq!(stage.step(Instant::now() + Duration::from_secs(30)), GlassMotion::Lost);
        assert!(!stage.glass.stands() && stage.studio.has_failed());
        assert!(stage.presence.remaining(Instant::now()).is_zero(), "landed: nothing would step it further");
        assert_eq!(stage.step(Instant::now()), GlassMotion::Rested);
    }

    #[test]
    fn glass_turned_off_mid_slide_leaves_the_content_at_its_rest_with_no_call_to_the_window() {
        let (_record, mut stage) = stage();
        stage.set(0).expect("glass");
        let rest = |stage: &Stage| stage.glass.layer.as_ref().and_then(super::Layer::rest);
        assert_eq!(rest(&stage), None, "nothing moves");
        stage.leave();
        assert_eq!(stage.step(Instant::now()), GlassMotion::Moving);
        assert_eq!(rest(&stage), Some((0.0, (0.0, 40.0))), "what the studio sets as it takes the glass");
        stage.studio.clear();
        assert_eq!(rest(&stage), None, "it did, once");
        let (glass, content) = stage.parts();
        glass.forget_lost(content).expect("settled");
        assert!(stage.glass.layer.is_none());
        let now = Instant::now();
        assert!(stage.presence.remaining(now).is_zero(), "the next motion starts from there");
        assert_eq!(stage.presence.at(now, 96), (0.0, (0.0, 40.0)));
    }

    #[test]
    fn a_slide_that_ended_has_nowhere_left_to_land() {
        let (_record, mut stage) = stage();
        stage.set(0).expect("glass");
        stage.leave();
        assert_eq!(stage.step(Instant::now()), GlassMotion::Moving);
        assert_eq!(stage.step(Instant::now() + Duration::from_secs(120)), GlassMotion::Rested);
        assert_eq!(stage.glass.layer.as_ref().and_then(super::Layer::rest), None);
    }

    #[test]
    fn another_window_s_loss_is_said_by_this_one_s_next_step_too() {
        let (record, mut stage) = stage();
        stage.set(0).expect("glass");
        let mut other = stage.studio.layer(window(2), look(0)).expect("glass");
        record.break_running();
        assert!(other.follow(look(1)).is_err());
        assert!(!stage.glass.stands());
        assert_eq!(stage.step(Instant::now()), GlassMotion::Lost);
    }

    #[test]
    fn glass_refused_leaves_none_and_does_not_cut_short_a_motion_the_compositor_plays() {
        let (record, mut stage) = stage();
        stage.leave();
        record.refuse_starts(true);
        assert!(stage.set(0).is_err() && !stage.glass.stands());
        assert!(!stage.presence.remaining(Instant::now()).is_zero());
        record.refuse_starts(false);
        assert!(stage.studio.try_again());
        stage.set(0).expect("glass now");
        record.break_running();
        assert!(stage.set(1).is_err());
        assert!(stage.presence.remaining(Instant::now()).is_zero(), "by hand it lands");
    }

    #[test]
    fn glass_hides_while_the_window_shows_no_frame_and_keeps_its_pane_and_compositor() {
        let (record, mut stage) = stage();
        stage.set(0).expect("glass");
        record.forget();
        let (glass, content) = stage.parts();
        glass.cloak(content);
        assert_eq!(record.calls(), ["fade 0"]);
        stage.shown = false;
        stage.set(0).expect("placed before the frame is drawn");
        assert_eq!(record.calls(), ["fade 0"], "a frame that then fails leaves no glass alone");
        stage.shown = true;
        let (glass, content) = stage.parts();
        assert!(glass.follow(content, Instant::now()).expect("shown"));
        assert_eq!(record.calls(), ["fade 0", "fade 1"], "back with the frame, the same pane");
        assert_eq!((record.started(), record.panes()), (1, 1));
    }

    #[test]
    fn a_rebind_hides_the_glass_before_anything_can_fail_and_never_makes_it_again() {
        let source = include_str!("../surface.rs");
        let rebind = source.split_once("pub fn rebind(").and_then(|(_, rest)| rest.split_once("\n    }\n"));
        let (body, _) = rebind.expect("the function");
        let cloak = body.find("self.cloak_glass();").expect("it hides the glass");
        assert!(cloak < body.find('?').expect("what can fail"));
        assert_eq!(body.matches("glass").count(), 1, "and leaves it alone otherwise");
        let draw = &source[source.find("fn draw_base(").expect("the function")..];
        let shown = draw.find("self.shown = Some(staged);").expect("a frame shown");
        assert!(shown < draw.find("self.follow_presence()").expect("the glass shown with it"));
    }

    #[test]
    fn a_window_draws_its_tint_by_the_glass_it_has() {
        let tint = Color { alpha: 0.6, ..Color::from_rgb8(20, 22, 26) };
        assert_eq!(tint_over(true, tint), tint);
        assert_eq!(tint_over(false, tint), Color::from_rgb8(20, 22, 26));
    }

    #[test]
    fn a_window_starts_without_glass_and_only_glass_names_its_compositor() {
        assert!(include_str!("../surface.rs").contains("            glass: WindowGlass::none(),\n"));
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        rust_files_under(&source, &mut files);
        assert!(files.len() > 500, "the whole source was looked at");
        let own = [source.join("render").join("glass"), source.join("platform").join("glass")];
        for file in files.iter().filter(|file| !own.iter().any(|folder| file.starts_with(folder))) {
            let text = std::fs::read_to_string(file).expect("a source file");
            for name in ["UI::Composition", "DispatcherQueue", "WinRT::Composition"] {
                assert!(!text.contains(name), "{} names {name}", file.display());
            }
        }
    }
}
