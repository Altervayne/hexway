//! Placement outlines: while a hive's windows move, each screen they land on
//! shows where each one goes, in a click-through window that never takes a
//! click or the focus. An outline arrives with the click and fades once the
//! last member has landed or the switch stops. With Windows animations off,
//! or `[hives] outlines` off, there are none. Each screen's window is made
//! the first time it is needed and kept, hidden, after.

// -- Crate Imports --
use super::AppState;
use super::timers::OUTLINE_TIMER;
use crate::app::hives::switch_plan::MemberTarget;
use crate::error::Error;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, WindowHandle, create_outline_window};
use crate::render::{
    Color, DpiScale, LogicalPoint, LogicalRect, MotionScale, Presence, SurfaceOpacity,
    Timing, WindowSurface,
};
use crate::ui::OutlinePainter;
use crate::ui::motion::HOVER;

/// How outlines arrive and fade: a fade only, where they stand.
const ARRIVE: Timing = HOVER.enter;
const FADE: Timing = HOVER.exit;
/// The outline surface's own size: it draws nothing, its layers show all.
const NO_PAINT: PhysicalSize = PhysicalSize {
    width: 1,
    height: 1,
};

/// One screen's outline window. Field order is drop order: the surface
/// releases before its window is destroyed.
pub(super) struct OutlineInstance {
    device_name: String,
    handle: WindowHandle,
    surface: WindowSurface,
    shown: bool,
    window: Window,
}

impl AppState {
    /// Show where each of `targets` lands, on every screen one goes to.
    pub(super) fn show_outlines(&mut self, targets: &[MemberTarget]) {
        if !self.settings.effective.hives.outlines
            || self.motion_scale == MotionScale::Off
            || self.render_device_lost
            || targets.is_empty()
        {
            return;
        }
        self.host.handle().stop_timer(OUTLINE_TIMER);
        let color = self.settings.palette.accent;
        for screen in self.hive_screens() {
            let zones: Vec<LogicalRect> = targets
                .iter()
                .filter(|target| target.screen.eq_ignore_ascii_case(&screen.device_name))
                .map(|target| zone_in(screen.work_area, screen.dpi, target))
                .collect();
            if !zones.is_empty() {
                self.draw_outline(
                    &screen.device_name,
                    screen.work_area,
                    screen.dpi,
                    zones,
                    color,
                );
            }
        }
    }

    /// Draw `zones` on the outline window of the screen `device_name`,
    /// making it the first time.
    fn draw_outline(
        &mut self,
        device_name: &str,
        work: ScreenRectangle,
        dpi: u32,
        zones: Vec<LogicalRect>,
        color: Color,
    ) {
        let found = self
            .hives
            .outlines
            .iter()
            .position(|instance| instance.device_name == device_name);
        let index = match found {
            Some(index) => index,
            None => match self.make_outline(device_name, work, dpi) {
                Ok(instance) => {
                    self.hives.outlines.push(instance);
                    self.hives.outlines.len() - 1
                }
                Err(error) => {
                    eprintln!("hexway: placement outlines are unavailable: {error}");
                    return;
                }
            },
        };
        let motion = self.motion_scale;
        let instance = &mut self.hives.outlines[index];
        instance.handle.move_to(work);
        let mut painter = OutlinePainter::new(zones, color);
        let presence = if instance.shown {
            Presence::Rest(1.0)
        } else {
            Presence::ShowFrom {
                offset: LogicalPoint { x: 0.0, y: 0.0 },
                timing: ARRIVE,
            }
        };
        let drawn = instance
            .surface
            .resize(NO_PAINT, dpi)
            .and_then(|()| instance.surface.set_presence(presence, motion))
            .and_then(|()| {
                instance.surface.draw_with_layers(
                    &self.render_device,
                    Color::TRANSPARENT,
                    motion,
                    &mut painter,
                )
            });
        match drawn {
            Ok(()) if !instance.shown => {
                instance.shown = true;
                instance.window.show();
            }
            Ok(()) => {}
            Err(error) => self.note_render_failure("placement outline draw failed", &error),
        }
    }

    /// A hidden outline window for the screen `device_name`.
    fn make_outline(
        &self,
        device_name: &str,
        work: ScreenRectangle,
        dpi: u32,
    ) -> Result<OutlineInstance, Error> {
        let window = create_outline_window(work)?;
        let mut surface = self.render_device.create_window_surface(
            window.handle(),
            NO_PAINT,
            dpi,
            SurfaceOpacity::Translucent,
        )?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        Ok(OutlineInstance {
            device_name: device_name.to_owned(),
            handle: window.handle(),
            surface,
            shown: false,
            window,
        })
    }

    /// Fade every outline shown; they hide when the fade ends.
    pub(super) fn fade_outlines(&mut self) {
        let motion = self.motion_scale;
        let mut fading = false;
        for instance in self
            .hives
            .outlines
            .iter_mut()
            .filter(|instance| instance.shown)
        {
            let faded = instance
                .surface
                .set_presence(Presence::FadeOut(FADE), motion)
                .and_then(|()| instance.surface.commit());
            fading |= faded.is_ok();
        }
        if !fading {
            return;
        }
        let armed = self
            .host
            .handle()
            .start_interval_timer(OUTLINE_TIMER, FADE.duration);
        if armed.is_err() {
            self.on_outline_timer();
        }
    }

    /// The outlines' fade ended: they hide, their layers released.
    pub(super) fn on_outline_timer(&mut self) {
        self.host.handle().stop_timer(OUTLINE_TIMER);
        for instance in self
            .hives
            .outlines
            .iter_mut()
            .filter(|instance| instance.shown)
        {
            instance.shown = false;
            instance.window.hide();
            let released = instance
                .surface
                .release_layers()
                .and_then(|()| {
                    instance
                        .surface
                        .set_presence(Presence::Hidden, MotionScale::Off)
                })
                .and_then(|()| instance.surface.commit());
            if let Err(error) = released {
                eprintln!("hexway: a placement outline did not hide cleanly: {error}");
            }
        }
    }
}

/// Where `target` lands on a screen whose work area is `work`, in the
/// outline window's DIPs at `dpi`.
fn zone_in(work: ScreenRectangle, dpi: u32, target: &MemberTarget) -> LogicalRect {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let along = |span: i32, fraction: u16| (i64::from(span) * i64::from(fraction) / 10_000) as i32;
    let rect = target.rect;
    LogicalRect {
        left: scale.physical_to_logical(along(work.width(), rect.left)),
        top: scale.physical_to_logical(along(work.height(), rect.top)),
        right: scale.physical_to_logical(along(work.width(), rect.left + rect.width)),
        bottom: scale.physical_to_logical(along(work.height(), rect.top + rect.height)),
    }
}
