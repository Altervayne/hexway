//! Identify: every connected screen shows its number, large, in a
//! click-through window centred on it, for a moment, then fades. The numbers
//! are the ones the Screens page draws, so the person can tell which screen
//! is which. A second Identify starts over; nothing is ever focused.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::IDENTIFY_TIMER;
use crate::error::Error;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, create_outline_window};
use crate::render::{
    Color, DpiScale, Easing, LogicalPoint, Presence, SurfaceOpacity, Timing, WindowSurface,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{IDENTIFY_MARGIN, IDENTIFY_PLATE, draw_identify, screen_number};

/// How long the numbers stay, and how they arrive and fade.
const HOLD: Duration = Duration::from_secs(2);
const ARRIVE: Timing = Timing::new(150, Easing::Decelerate);
const FADE: Timing = Timing::new(150, Easing::Accelerate);

/// One screen's plate. Field order is drop order: the surface releases
/// before its window is destroyed.
pub(in crate::app::state) struct IdentifyPlate {
    surface: WindowSurface,
    window: Window,
}

/// The plates showing now, and whether they are fading.
#[derive(Default)]
pub(in crate::app::state) struct Identify {
    pub(super) plates: Vec<IdentifyPlate>,
    pub(super) fading: bool,
}

impl AppState {
    /// Show every connected screen's number on it.
    pub(in crate::app::state) fn identify_screens(&mut self) {
        self.screens.identify = Identify::default();
        if self.render_device_lost {
            return;
        }
        let screens = self.settings.screens.clone();
        for (index, screen) in screens.iter().enumerate() {
            let number = screen_number(&screen.monitor.device_name, index + 1).to_string();
            let name = match &screen.name {
                Some(name) => name.clone(),
                None => Phrase::new(copy::DISPLAY)
                    .with("number", number.clone())
                    .render(self.catalog()),
            };
            let monitor = &screen.monitor;
            match self.make_plate(monitor.work_area, monitor.dpi, &number, &name) {
                Ok(plate) => self.screens.identify.plates.push(plate),
                Err(error) => eprintln!("hexway: Identify could not show on a screen: {error}"),
            }
        }
        let fade_after = HOLD + ARRIVE.duration;
        if self
            .host
            .handle()
            .start_interval_timer(IDENTIFY_TIMER, fade_after)
            .is_err()
        {
            self.screens.identify = Identify::default();
        }
    }

    /// The numbers have had their time: they fade, then go.
    pub(in crate::app::state) fn on_identify_timer(&mut self) {
        let host = self.host.handle();
        host.stop_timer(IDENTIFY_TIMER);
        let identify = &mut self.screens.identify;
        if identify.fading || identify.plates.is_empty() {
            *identify = Identify::default();
            return;
        }
        identify.fading = true;
        let motion = self.motion_scale;
        for plate in &mut identify.plates {
            let faded = plate
                .surface
                .set_presence(Presence::FadeOut(FADE), motion)
                .and_then(|()| plate.surface.commit());
            if faded.is_err() {
                plate.window.hide();
            }
        }
        if host.start_interval_timer(IDENTIFY_TIMER, FADE.duration).is_err() {
            *identify = Identify::default();
        }
    }

    /// A plate for the screen whose work area is `work`, centred on it.
    fn make_plate(
        &self,
        work: ScreenRectangle,
        dpi: u32,
        number: &str,
        name: &str,
    ) -> Result<IdentifyPlate, Error> {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let side = scale.logical_to_physical(IDENTIFY_PLATE + IDENTIFY_MARGIN * 2.0);
        let left = work.left + (work.width() - side) / 2;
        let top = work.top + (work.height() - side) / 2;
        let placement = ScreenRectangle {
            left,
            top,
            right: left + side,
            bottom: top + side,
        };
        let window = create_outline_window(placement)?;
        let size = PhysicalSize {
            width: side.max(1) as u32,
            height: side.max(1) as u32,
        };
        let mut surface = self.render_device.create_window_surface(
            window.handle(),
            size,
            dpi,
            SurfaceOpacity::Translucent,
        )?;
        let style = self.settings.effective.look.start_style;
        let palette = self.settings.palette;
        surface.set_presence(
            Presence::ShowFrom {
                offset: LogicalPoint { x: 0.0, y: 0.0 },
                timing: ARRIVE,
            },
            self.motion_scale,
        )?;
        surface.draw(&self.render_device, Color::TRANSPARENT, |context| {
            draw_identify(context, &palette, style, number, name)
        })?;
        window.show();
        Ok(IdentifyPlate { surface, window })
    }
}
