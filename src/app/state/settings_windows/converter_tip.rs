//! Tips in the converter window. The pointer's rest on Swap or on a unit of
//! the open picker shows the control's tip after the hover card's rest, the
//! keyboard's focus on Swap at once, under the control; a press, a leave, the
//! window losing the front or its close hides it, and a tip shown swaps to the next
//! control's without waiting. The tip is a `TipSurface`, a topmost window
//! that every show raises, so it stands over a converter kept on top, left
//! out of captures only while a recording runs; made at the first tip.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::CONVERTER_TIP_TIMER;
use crate::app::status::{CardStep, CardTiming, TimerAsk};
use super::super::settings_instance::SettingsInstance;
use crate::app::tip_surface::{TipLook, TipPlace, TipStand, TipSurface};
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, LogicalRect, RenderDevice};
use crate::ui::{CardContent, ConverterTip, ConverterTipOwner};

/// The tip's timing, its window once made, and its clock.
#[derive(Default)]
pub(in crate::app::state) struct ConverterTipSide {
    timing: CardTiming<ConverterTipOwner>,
    surface: Option<TipSurface>,
    started: Option<Instant>,
}

impl ConverterTipSide {
    fn now(&mut self) -> Duration {
        self.started.get_or_insert_with(Instant::now).elapsed()
    }

    /// Move the window onto `device`, when it was made.
    pub(in crate::app::state) fn rebind(&mut self, device: &RenderDevice) -> Result<(), crate::render::Error> {
        self.surface.as_mut().map_or(Ok(()), |surface| surface.rebind(device))
    }

    /// The control whose tip is showing, which a resize or a move shows again
    /// at the control's new place; none while one only waits its rest.
    fn reshown(&self) -> Option<ConverterTipOwner> {
        self.timing.shown()
    }

    /// Whether a tip is showing, or waiting its rest.
    #[cfg(test)]
    fn is_idle(&self) -> bool {
        self.timing.current().is_none()
    }
}

impl AppState {
    /// The window whose tip is called for now, and the tip: the converter's,
    /// or the history window's.
    fn called_tip(&self) -> Option<(&SettingsInstance, ConverterTip)> {
        let apps = &self.settings_app;
        let converter = apps.converter_window.as_ref().and_then(|instance| Some((instance, instance.view.converter_tip()?)));
        converter.or_else(|| apps.modules_window.as_ref().and_then(|instance| Some((instance, instance.view.modules_tip()?))))
    }

    /// The pointer or the focus moved in the converter window or the history
    /// window: the tip follows. A press hides it at once.
    pub(in crate::app::state) fn follow_converter_tip(&mut self) {
        let apps = &self.settings_app;
        let open = apps.converter_window.as_ref().or(apps.modules_window.as_ref());
        if open.is_none() {
            return;
        }
        let pressed = apps.converter_window.as_ref().is_some_and(|instance| instance.view.converter_pressed())
            || apps.modules_window.as_ref().is_some_and(|instance| instance.view.modules_pressed());
        let called = self.called_tip().map(|(_, tip)| tip);
        let over = called.as_ref().map(|tip| tip.owner);
        let at_once = called.is_some_and(|tip| tip.immediate);
        let tip = &mut self.settings_app.converter_tip;
        let step = match pressed {
            true => tip.timing.cancel(),
            false => {
                let now = tip.now();
                let step = tip.timing.hover(over, now);
                // The keyboard's focus does not wait out the rest.
                match (at_once, step.timer) {
                    (true, TimerAsk::Start(_)) => tip.timing.timer(now, false),
                    _ => step,
                }
            }
        };
        self.apply_converter_tip_step(step);
    }

    /// The rest before a tip, or its stay after the pointer left, has run.
    pub(in crate::app::state) fn on_converter_tip_timer(&mut self) {
        let busy = self.settings_app.converter_window.is_none() && self.settings_app.modules_window.is_none();
        let tip = &mut self.settings_app.converter_tip;
        let now = tip.now();
        let step = tip.timing.timer(now, busy);
        self.apply_converter_tip_step(step);
    }

    /// The window changed size or place: a tip showing is shown again under
    /// its control where the control is now, or goes when the control has
    /// left. A tip still waiting its rest is placed when it shows.
    pub(in crate::app::state) fn reanchor_converter_tip(&mut self) {
        if let Some(owner) = self.settings_app.converter_tip.reshown() {
            self.show_converter_tip(owner);
        }
    }

    /// Any tip goes at once, and its timer stops.
    pub(in crate::app::state) fn drop_converter_tip(&mut self) {
        let step = self.settings_app.converter_tip.timing.cancel();
        self.apply_converter_tip_step(step);
        self.host.handle().stop_timer(CONVERTER_TIP_TIMER);
    }

    fn apply_converter_tip_step(&mut self, step: CardStep<ConverterTipOwner>) {
        let host = self.host.handle();
        match step.timer {
            TimerAsk::Keep => {}
            TimerAsk::Stop => host.stop_timer(CONVERTER_TIP_TIMER),
            TimerAsk::Start(wait) => {
                let _ = host.start_interval_timer(CONVERTER_TIP_TIMER, wait);
            }
        }
        if let Some(owner) = step.show {
            self.show_converter_tip(owner);
        }
        if step.hide {
            self.settings_app.converter_tip.surface.iter_mut().for_each(TipSurface::hide);
        }
    }

    fn show_converter_tip(&mut self, owner: ConverterTipOwner) {
        let (palette, style, motion) = (self.settings.palette, self.settings.effective.look.start_style, self.motion_scale);
        let recording = self.screen_tool.recording_runs();
        let shown = self.called_tip().and_then(|(instance, tip)| {
            let tip = Some(tip).filter(|tip| tip.owner == owner)?;
            let handle = instance.handle;
            let screen = handle.monitor_work_area().unwrap_or_else(|| handle.screen_bounds());
            let origin = handle.client_origin();
            Some((tip, (origin.x, origin.y), (screen, instance.dpi)))
        });
        let Some((tip, origin, (screen, dpi))) = shown else {
            return self.settings_app.converter_tip.surface.iter_mut().for_each(TipSurface::hide);
        };
        let place = TipPlace { anchor: tip_anchor(origin, dpi, tip.anchor), screen, dpi, side: TipStand::Under };
        if self.settings_app.converter_tip.surface.is_none() {
            match TipSurface::new(&self.render_device) {
                Ok(surface) => self.settings_app.converter_tip.surface = Some(surface),
                Err(error) => return eprintln!("hexway: the tip is unavailable: {error}"),
            }
        }
        let Some(surface) = self.settings_app.converter_tip.surface.as_mut() else {
            return;
        };
        let ConverterTip { words, chord, .. } = tip;
        let content = CardContent { title: None, lines: words };
        let look = TipLook { style, palette: &palette, motion, recording };
        if let Err(error) = surface.show(&self.render_device, (&content, &chord), (place, look)) {
            self.note_render_failure("a tip failed", &error);
        }
    }
}

/// The rectangle a control's tip stands under, on the desktop: `control`, in
/// the window's DIPs, moved to the screen from the point where the window's
/// client area starts.
pub(in crate::app::state) fn tip_anchor((left, top): (i32, i32), dpi: u32, control: LogicalRect) -> ScreenRectangle {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let physical = |value: f32| scale.logical_to_physical(value);
    ScreenRectangle {
        left: left + physical(control.left),
        top: top + physical(control.top),
        right: left + physical(control.right),
        bottom: top + physical(control.bottom),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ConverterTipSide, tip_anchor};
    use crate::app::status::TimerAsk;
    use crate::platform::ScreenRectangle;
    use crate::render::LogicalRect;
    use crate::ui::ConverterTipOwner;
    use std::time::Duration;

    #[test]
    fn a_rest_of_four_hundred_milliseconds_shows_the_tip_and_a_close_kills_its_timer() {
        let mut side = ConverterTipSide::default();
        let owner = ConverterTipOwner::Unit(3);
        let resting = side.timing.hover(Some(owner), Duration::ZERO);
        assert_eq!(resting.timer, TimerAsk::Start(Duration::from_millis(400)), "the rest is 400 ms");
        let shown = side.timing.timer(Duration::from_millis(400), false);
        assert_eq!(shown.show, Some(owner));
        // What a close does to a tip showing: it goes, and the timer stops.
        let closing = side.timing.cancel();
        assert!(closing.hide && closing.timer == TimerAsk::Stop, "{closing:?}");
        assert!(side.is_idle());
    }

    #[test]
    fn only_a_tip_showing_is_shown_again_after_a_resize() {
        let mut side = ConverterTipSide::default();
        assert_eq!(side.reshown(), None, "nothing up");
        side.timing.hover(Some(ConverterTipOwner::Swap), Duration::ZERO);
        assert_eq!(side.reshown(), None, "still waiting its rest");
        side.timing.timer(Duration::from_millis(400), false);
        assert_eq!(side.reshown(), Some(ConverterTipOwner::Swap), "showing");
        side.timing.cancel();
        assert_eq!(side.reshown(), None, "gone");
    }

    #[test]
    fn a_press_before_the_rest_ends_cancels_the_wait() {
        let mut side = ConverterTipSide::default();
        side.timing.hover(Some(ConverterTipOwner::Swap), Duration::ZERO);
        let pressed = side.timing.cancel();
        assert!(!pressed.hide && pressed.timer == TimerAsk::Stop);
        assert!(side.is_idle());
    }

    #[test]
    fn the_anchor_is_the_control_in_the_window_s_client_on_the_desktop() {
        let origin = (1008, 200);
        let control = LogicalRect { left: 100.0, top: 50.0, right: 130.0, bottom: 70.0 };
        let anchor = tip_anchor(origin, 96, control);
        assert_eq!(anchor, ScreenRectangle { left: 1008 + 100, top: 250, right: 1008 + 130, bottom: 270 });
        let scaled = tip_anchor(origin, 192, control);
        assert_eq!((scaled.right - scaled.left, scaled.bottom - scaled.top), (60, 40), "twice the pixels at 200 percent");
    }
}
