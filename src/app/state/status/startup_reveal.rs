//! The startup reveal, when the person asked for it: as Hexway starts, every
//! bar that shows from the start fades in on the compositor and its line
//! sweeps along it once. Input is taken from the first frame. A bar that
//! pops out starts hidden and is simply there when it first shows; with
//! motion off, or calm on energy saver, every bar is simply there.

// -- Crate Imports --
use super::super::AppState;
use crate::config::BarVisibility;
use crate::render::{Easing, LogicalPoint, MotionScale, Presence, Timing};

/// The bars' fade in.
const FADE_IN: Timing = Timing::new(150, Easing::Linear);

impl AppState {
    /// Play the reveal on every bar that shows from the start, before their
    /// first frames draw.
    pub(in crate::app::state) fn begin_startup_reveal(&mut self) {
        let wanted = self.settings.effective.personality.startup_reveal;
        for index in 0..self.bars.len() {
            let device = &self.bars[index].monitor_device_name;
            let screen = self.settings.screens.iter().position(|screen| screen.monitor.device_name.eq_ignore_ascii_case(device));
            let bar = screen.and_then(|screen| self.settings.effective.screen_bars.get(screen));
            if !reveals(wanted, self.motion_scale, bar.map(|bar| bar.pop_out.visibility)) {
                continue;
            }
            let instance = &mut self.bars[index];
            instance.bar.start_reveal();
            let rise = Presence::ShowFrom {
                offset: LogicalPoint { x: 0.0, y: 0.0 },
                timing: FADE_IN,
            };
            let surface = &mut instance.surface;
            let shown = surface
                .set_presence(Presence::Hidden, MotionScale::Off)
                .and_then(|()| surface.set_presence(rise, self.motion_scale));
            if let Err(error) = shown {
                self.note_render_failure("bar reveal failed", &error);
            }
        }
    }
}

/// Whether a bar plays the reveal: when the person `wanted` it, with motion
/// on, for a bar shown from the start (`visibility`, `None` for a screen's
/// bar with no settings of its own, always shown).
fn reveals(wanted: bool, motion: MotionScale, visibility: Option<BarVisibility>) -> bool {
    wanted && motion != MotionScale::Off && visibility.is_none_or(|visibility| visibility == BarVisibility::Always)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::reveals;
    use crate::config::BarVisibility;
    use crate::render::MotionScale;

    #[test]
    fn only_a_bar_shown_from_the_start_with_motion_on_reveals_when_asked() {
        let always = Some(BarVisibility::Always);
        assert!(reveals(true, MotionScale::Full, always) && reveals(true, MotionScale::Reduced, None));
        assert!(!reveals(false, MotionScale::Full, always), "only when asked");
        assert!(!reveals(true, MotionScale::Off, always), "motion off: simply there");
        assert!(!reveals(true, MotionScale::Full, Some(BarVisibility::PopOut)), "a bar that pops out: no reveal");
    }
}
