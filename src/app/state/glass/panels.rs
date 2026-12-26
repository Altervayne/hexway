//! The menus, previews, status panels and Start on glass: the window list
//! surface, the submenu beside it, the status window and Start's. Their glass
//! is made as they open and goes as they hide, so none is held for a window
//! that shows nothing. They arrive and leave as the bars
//! slide, by hand with each composed frame, and at rest ask for none.
//!
//! A panel that leaves holds nothing to draw any more, so one whose glass is
//! lost then ends at once.

// -- Std Imports --
use std::rc::Rc;
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::live_settings::LiveSettings;
use super::super::surface_exit::SurfaceId;
use super::GlassSide;
use super::bar_steps::{self, Slid, Standing, SteppedBars};
use super::stand::{GlassStand, SETTLE};
use crate::platform::WindowHandle;
use crate::render::theme::GlassPanel;
use crate::render::{Easing, GlassMotion, GlassState, GlassStudio, LogicalPoint, MotionScale, Presence, Timing, WindowSurface};

/// How long a panel that comes in at once is held unseen for the glass made
/// with it: that is composed after the frame drawn on it.
const COMPOSED: Timing = Timing::new(1, Easing::Linear).after(SETTLE.as_millis() as u64);

/// A window that takes glass while it is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GlassPanelId {
    Flyout,
    Submenu,
    Status,
    Start,
}

impl GlassPanelId {
    const ALL: [GlassPanelId; 4] = [GlassPanelId::Flyout, GlassPanelId::Submenu, GlassPanelId::Status, GlassPanelId::Start];

    /// The panel whose exit is booked as `id`, if it takes glass.
    fn leaving_as(id: SurfaceId) -> Option<GlassPanelId> {
        Self::ALL.into_iter().find(|panel| panel.exit() == id)
    }

    fn exit(self) -> SurfaceId {
        match self {
            GlassPanelId::Flyout => SurfaceId::Flyout,
            GlassPanelId::Submenu => SurfaceId::Submenu,
            GlassPanelId::Status => SurfaceId::Status,
            GlassPanelId::Start => SurfaceId::Start,
        }
    }
}

/// What the panels draw with on glass and what their glass comes from, while
/// they may have any.
pub(in crate::app::state) fn panel_glass<'a>(settings: &'a LiveSettings, side: &'a GlassSide) -> Option<(&'a Rc<GlassPanel>, &'a GlassStudio)> {
    let look = settings.panel_glass.as_ref().filter(|_| side.state == Some(GlassState::Glass))?;
    Some((look, &side.studio))
}

impl AppState {
    fn panels_may_have_glass(&self) -> bool {
        panel_glass(&self.settings, &self.glass).is_some()
    }

    fn panel_is_open(&self, panel: GlassPanelId) -> bool {
        match panel {
            GlassPanelId::Flyout => self.flyout.visible,
            GlassPanelId::Submenu => self.flyout.submenu.visible,
            GlassPanelId::Status => self.status_flyout.visible,
            GlassPanelId::Start => self.start.visible,
        }
    }

    /// The clock ticked: draw again every open panel with glass whose last
    /// frame failed, that no composed frame asks for any more.
    pub(in crate::app::state) fn retry_failed_panels(&mut self) {
        let now = Instant::now();
        for panel in GlassPanelId::ALL {
            // One that leaves has nothing to draw, and a lost device draws
            // every window again once it is replaced.
            let draws = self.panel_is_open(panel) && !self.render_device_lost;
            let may = self.panels_may_have_glass();
            let (surface, stand) = self.panel_parts(panel);
            if stand.retries(now, draws && (may || surface.has_glass())) {
                self.draw_panel_now(panel);
            }
        }
    }

    /// How a panel that is not up comes in, asked to as `presence`: so, or,
    /// where that would show it at once, when the glass it is given has been
    /// composed. That is a time and no answer, so none waits longer.
    pub(in crate::app::state) fn panel_arrival(&self, presence: Presence) -> (Presence, MotionScale) {
        arrival(presence, self.motion_scale, self.panels_may_have_glass())
    }

    /// Whether `window` is a panel over glass that shows nothing yet: the
    /// pointer goes for what is seen there, and does nothing to it.
    pub(in crate::app::state) fn is_unseen_panel(&self, window: WindowHandle) -> bool {
        let submenu = &self.flyout.submenu;
        let panels = [
            (self.flyout.handle, &self.flyout.surface),
            (submenu.handle(), &submenu.surface),
            (self.status_flyout.handle, &self.status_flyout.surface),
            (self.start.handle, &self.start.surface),
        ];
        panels.iter().any(|(handle, surface)| *handle == window && surface.has_glass() && !surface.is_seen())
    }

    /// Have every panel on glass step with the composed frames while it moves.
    /// Call it after every presence set on one; without glass its compositor
    /// plays the motion, and this does nothing.
    pub(in crate::app::state) fn follow_panels(&mut self) {
        let now = Instant::now();
        let panels = Panels(self);
        (0..panels.count()).for_each(|index| bar_steps::follow(&panels, index, now));
    }

    /// `panel` was drawn, its glass having `stood` before: go on with its
    /// motion, and see to the other windows should the glass be lost.
    pub(in crate::app::state) fn after_panel_frame(&mut self, stood: bool) {
        self.follow_panels();
        self.cover_after_loss(stood);
        self.release_thumbnails();
        self.quiet_notch();
    }

    /// The window of `id` hid: its glass, if it had any, goes. Lands with the
    /// next commit.
    pub(in crate::app::state) fn put_panel_glass_away(&mut self, id: SurfaceId) -> Result<(), crate::render::Error> {
        GlassPanelId::leaving_as(id).map_or(Ok(()), |panel| {
            let (surface, stand) = self.panel_parts(panel);
            stand.put_away(surface)
        })
    }

    /// A frame was composed: every panel that moves takes its next step.
    pub(super) fn step_panels(&mut self) {
        bar_steps::step_all(&mut Panels(self), Instant::now);
    }

    /// Draw every panel on glass that may have none now, or has lost it,
    /// opaque at once, and end one that is leaving.
    pub(super) fn cover_lost_panels(&mut self) {
        for panel in GlassPanelId::ALL {
            let may = self.panels_may_have_glass();
            let (surface, stand) = self.panel_parts(panel);
            if stand.is_drawn_on() && !(may && surface.has_glass()) {
                self.draw_panel_now(panel);
            }
        }
    }

    fn draw_panel_now(&mut self, panel: GlassPanelId) {
        if self.exits.is_leaving(panel.exit()) {
            self.finish_exit(panel.exit());
            return;
        }
        match panel {
            GlassPanelId::Flyout => self.place_and_draw_flyout(),
            GlassPanelId::Submenu => self.place_and_draw_submenu(),
            GlassPanelId::Status => self.place_and_draw_status(),
            GlassPanelId::Start => self.draw_start_now(),
        }
    }

    fn panel_parts(&mut self, panel: GlassPanelId) -> (&mut WindowSurface, &mut GlassStand) {
        match panel {
            GlassPanelId::Flyout => (&mut self.flyout.surface, &mut self.flyout.glass),
            GlassPanelId::Submenu => (&mut self.flyout.submenu.surface, &mut self.flyout.submenu.glass),
            GlassPanelId::Status => (&mut self.status_flyout.surface, &mut self.status_flyout.glass),
            GlassPanelId::Start => (&mut self.start.surface, &mut self.start.glass),
        }
    }
}

/// `panel_arrival`, for one opened with its menu borrowed.
pub(in crate::app::state) fn arrival(presence: Presence, motion: MotionScale, glass: bool) -> (Presence, MotionScale) {
    let at_once = motion == MotionScale::Off || matches!(presence, Presence::Rest(_));
    if glass && at_once {
        return (Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: COMPOSED }, MotionScale::Reduced);
    }
    (presence, motion)
}

/// How a panel that is up stands once other content is swapped into it: shown
/// at rest, or as it is for what is left of the wait for glass made with it.
pub(in crate::app::state) fn swap_in(surface: &WindowSurface, motion: MotionScale) -> (Presence, MotionScale) {
    let left = surface.arrival_wait(Instant::now(), SETTLE);
    if left.is_zero() {
        return (Presence::Rest(1.0), motion);
    }
    let timing = Timing::new(1, Easing::Linear).after(left.as_millis() as u64);
    (Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 0.0 }, timing }, MotionScale::Reduced)
}

/// The panels as their steps move them.
struct Panels<'a>(&'a mut AppState);

impl SteppedBars for Panels<'_> {
    fn count(&self) -> usize {
        GlassPanelId::ALL.len()
    }

    fn standing(&self, index: usize, now: Instant) -> Standing {
        let (flyout, status) = (&self.0.flyout, &self.0.status_flyout);
        let (surface, stand) = match GlassPanelId::ALL[index] {
            GlassPanelId::Flyout => (&flyout.surface, &flyout.glass),
            GlassPanelId::Submenu => (&flyout.submenu.surface, &flyout.submenu.glass),
            GlassPanelId::Status => (&status.surface, &status.glass),
            GlassPanelId::Start => (&self.0.start.surface, &self.0.start.glass),
        };
        Standing {
            glass: surface.has_glass() && self.0.panels_may_have_glass(),
            // One that leaves has let go of what it draws, and only slides.
            hidden: self.0.exits.is_leaving(GlassPanelId::ALL[index].exit()),
            slides: surface.slide_is_owed(),
            lags: stand.lags(now),
            waits: stand.waits(),
            due: true,
            failing: bar_steps::is_failing(stand.failed, now),
        }
    }

    fn slide(&mut self, index: usize, now: Instant) -> Slid {
        let panel = GlassPanelId::ALL[index];
        let stepped = match panel {
            // Its shadow goes with it.
            GlassPanelId::Start => self.0.start.step_presence(now),
            panel => self.0.panel_parts(panel).0.step_presence(now),
        };
        self.0.panel_parts(panel).1.stepped(stepped.is_ok(), now);
        match stepped {
            Ok(GlassMotion::Lost) => Slid::Lost,
            Ok(GlassMotion::Moving) => Slid::Set,
            Ok(GlassMotion::Rested) => {
                // Live thumbnails lie over the window, whatever its opacity.
                self.0.release_thumbnails();
                Slid::Set
            }
            Err(error) => {
                self.0.note_render_failure("panel step failed", &error);
                Slid::Failed
            }
        }
    }

    fn owe_frame(&mut self, index: usize) {
        self.0.panel_parts(GlassPanelId::ALL[index]).1.owed = true;
    }

    fn draw_frame(&mut self, index: usize) {
        self.0.draw_panel_now(GlassPanelId::ALL[index]);
    }

    fn beat_until(&self, end: Instant) {
        self.0.glass.beat_until(end);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COMPOSED, GlassPanelId, arrival};
    use crate::app::state::surface_exit::SurfaceId;
    use crate::render::{LogicalPoint, MotionScale, Presence};
    use crate::ui::motion::MENU;

    #[test]
    fn a_panel_is_found_by_the_exit_it_leaves_with_and_what_stays_solid_is_none() {
        for panel in GlassPanelId::ALL {
            assert_eq!(GlassPanelId::leaving_as(panel.exit()), Some(panel));
        }
        for solid in [SurfaceId::RunChip, SurfaceId::Notice(1), SurfaceId::Balloon(1), SurfaceId::Ring(1)] {
            assert_eq!(GlassPanelId::leaving_as(solid), None, "{solid:?}");
        }
    }

    /// Glass moves by hand, so a motion nobody follows would leave a panel
    /// where it started.
    #[test]
    fn every_motion_of_a_panel_is_followed_with_the_composed_frames() {
        let after = |source: &str, set: &str| {
            let motions: Vec<_> = source.match_indices(set).map(|(at, _)| at).collect();
            assert!(!motions.is_empty(), "{set}");
            motions.into_iter().for_each(|at| {
                let rest = &source[at..];
                let body = &rest[..rest.find("\n    }\n").expect("the function's end")];
                let followed = ["self.follow_panels();", "self.after_panel_frame(stood);", "self.place_and_draw_flyout();", "self.place_and_draw_status();", "self.draw_start_frame()"];
                assert!(followed.iter().any(|call| body.contains(call)), "{set}");
            });
        };
        after(include_str!("../preview_surface.rs"), ".set_presence(");
        after(include_str!("../flyout.rs"), "self.flyout.surface.set_presence(");
        after(include_str!("../flyout/submenu.rs"), "submenu.surface.set_presence(");
        after(include_str!("../status/panel_window.rs"), "self.status_flyout.surface.set_presence(");
        assert!(include_str!("../status/panel_window.rs").contains("self.after_panel_frame(stood);"));
        after(include_str!("../surface_exit/exits.rs"), "surface.set_presence(leave");
        after(include_str!("../start_lifecycle.rs"), "surface.set_presence(presence");
        assert!(include_str!("../start_glass.rs").contains("self.after_panel_frame(stood);"));
        assert!(include_str!("../flyout/flyout_place.rs").contains("self.after_panel_frame(stood);"));
    }

    #[test]
    fn a_panel_that_hides_gives_its_glass_back_on_both_ways_out() {
        let hide = include_str!("../surface_exit/exits.rs");
        let hide = &hide[hide.find("fn hide_left(").expect("the function")..];
        let put = hide.find("self.put_panel_glass_away(id)").expect("its glass goes");
        assert!(put < hide.find("surface.commit()").expect("the commit"), "with the commit that hides it");
        assert!(include_str!("../flyout/flyout_frame.rs").contains("self.put_panel_glass_away(SurfaceId::Flyout)"));
        assert!(include_str!("../flyout.rs").contains("CloseStep::ClearPresence => self.clear_flyout_presence(),"));
    }

    /// Its glass is composed after the frame drawn on it, and the tint alone
    /// would show until then.
    #[test]
    fn a_panel_that_would_show_at_once_is_held_unseen_two_frames_on_glass_and_not_at_all_without() {
        let rises = Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 8.0 }, timing: MENU.enter };
        let held = Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: COMPOSED };
        assert_eq!(arrival(rises, MotionScale::Off, true), (held, MotionScale::Reduced));
        assert_eq!(arrival(Presence::Rest(1.0), MotionScale::Full, true), (held, MotionScale::Reduced));
        for motion in [MotionScale::Full, MotionScale::Reduced] {
            assert_eq!(arrival(rises, motion, true), (rises, motion), "it fades in from nothing");
        }
        for presence in [rises, Presence::Rest(1.0)] {
            assert_eq!(arrival(presence, MotionScale::Off, false), (presence, MotionScale::Off));
        }
        assert_eq!((COMPOSED.delay + COMPOSED.duration).as_millis(), 35, "a time, so no opening waits on an answer");
    }

    /// They show at any opacity of the window beneath them.
    #[test]
    fn live_thumbnails_wait_for_the_step_that_ends_the_arrival_and_no_timer_on_glass() {
        let source = include_str!("panels.rs");
        let slide = &source[source.find("fn slide(").expect("the function")..];
        let place = |text: &str| slide.find(text).expect("a call");
        assert!(place("step_presence(now)") < place("GlassMotion::Rested) =>") && place("GlassMotion::Rested) =>") < place("release_thumbnails()"));
        assert!(!include_str!("../preview_hold.rs").contains("start_interval_timer"));
        let shown = include_str!("../preview_surface.rs");
        let place = |text: &str| shown.find(text).expect("a call");
        assert!(place("PreviewMotion::stepped()") < place("} else if let Some(wait) = arrives {"));
        let held = include_str!("../flyout.rs");
        assert!(held.contains("self.hold_thumbnails(presence);\n        self.place_and_draw_flyout();"));
    }

    /// Shown at once, it would stand on its bare tint until its glass is there.
    #[test]
    fn what_is_swapped_into_a_panel_or_held_by_a_click_keeps_the_rest_of_the_wait() {
        let sources = [
            include_str!("../flyout.rs"),
            include_str!("../status/panel_window.rs"),
            include_str!("../preview_hold.rs"),
            include_str!("../preview_surface.rs"),
        ];
        for source in sources {
            assert!(source.contains("swap_in(&self."));
        }
        for source in &sources[..3] {
            assert!(!source.contains("Presence::Rest("));
        }
    }

    /// It has let go of its rows by then, so no opaque frame can be drawn.
    #[test]
    fn a_panel_that_loses_its_glass_on_its_way_out_ends_there() {
        let source = include_str!("panels.rs");
        let draw = &source[source.find("fn draw_panel_now(").expect("the function")..];
        let place = |text: &str| draw.find(text).expect("a call");
        assert!(place("self.finish_exit(panel.exit());") < place("self.place_and_draw_flyout()"));
    }
}
