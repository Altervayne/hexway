//! The dock's icons growing under the pointer, as the application drives it:
//! whether they may (the setting, full motion, no contrast theme, a graphics
//! card to draw it, and nothing opened from a bar that holds the pointer), and
//! the frames it takes. The pointer's moves ask for a frame once the last is
//! old enough; the easing in and out runs on a one-shot timer set after each
//! frame, only while there is further to go. The same timer looks for the
//! pointer while it is between two icons, where the window is cut away. A dock
//! at rest, or grown under a still pointer on an icon, sets none. A plate on
//! its way between floating and spread takes its frames the same way.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::bar_instance::BarInstance;
use crate::platform::{PhysicalPoint, TimerId, WindowHandle, cursor_position};
use crate::render::{DpiScale, LogicalPoint, MotionScale};
use crate::ui::{MagnifyRest, Magnify, PointerPlace, WindowFlyout};

/// The bar timer the growth's next frame, or next look, fires.
const MAGNIFY_TIMER: TimerId = TimerId(75);

/// Whether icons grow: `wanted` by the setting, under `motion`, with `rest`
/// keeping them at their size or not, and something up that holds them there
/// or not.
fn magnify_mode(wanted: bool, motion: MotionScale, rest: Option<MagnifyRest>, held: bool) -> Magnify {
    match (wanted && motion.travels() && rest.is_none(), held) {
        (false, _) => Magnify::Off,
        (true, true) => Magnify::Held,
        (true, false) => Magnify::On,
    }
}

/// What keeps icons at their size besides the settings that say so
/// themselves: Windows animating nothing (`animates` false), energy saver
/// calming Hexway (`calm`), a contrast theme, or a device that draws in
/// `software`, whose frames are too slow for it.
pub(super) fn magnify_rest(animates: bool, calm: bool, contrast: bool, software: bool) -> Option<MagnifyRest> {
    [
        (contrast, MagnifyRest::ContrastTheme),
        (!animates, MagnifyRest::WindowsAnimations),
        (calm, MagnifyRest::EnergySaver),
        (software, MagnifyRest::SoftwareRenderer),
    ]
    .into_iter()
    .find_map(|(rests, why)| rests.then_some(why))
}

impl BarInstance {
    /// The pointer moved along a grown dock: it draws again now, or at the
    /// timer's turn when it only just drew.
    pub(super) fn ask_magnified_frame(&self) {
        if self.bar.magnify_due(Instant::now()) {
            self.handle.invalidate_all();
        } else {
            self.arm_magnify_timer();
        }
    }

    /// See to the row again when it says so; when it does not, no timer. One
    /// that cannot be set leaves the rest to the next move.
    pub(super) fn arm_magnify_timer(&self) {
        // On glass the growth goes with the composed frames.
        let wait = self.bar.magnify_wait().filter(|_| !(self.surface.has_glass() && self.bar.magnify_lags()));
        match wait {
            Some(wait) => drop(self.handle.start_interval_timer(MAGNIFY_TIMER, wait)),
            None => self.handle.stop_timer(MAGNIFY_TIMER),
        }
    }

    /// Where the pointer is over this bar's window, or beside it, and what is
    /// under it and at the icon next to it.
    pub(super) fn pointer_place(&self) -> Option<PointerPlace> {
        let point = cursor_position()?;
        let origin = self.handle.client_origin();
        let at = self.surface.to_bar_local(PhysicalPoint { x: point.x - origin.x, y: point.y - origin.y });
        let (scale, content) = (DpiScale::from_dots_per_inch(self.dpi), self.surface.content_origin());
        let on_screen = |icon: LogicalPoint| PhysicalPoint {
            x: origin.x + scale.logical_to_physical(icon.x + content.x),
            y: origin.y + scale.logical_to_physical(icon.y + content.y),
        };
        let icon_shows = self.bar.icon_beside(at).is_some_and(|icon| self.handle.is_under(on_screen(icon)));
        Some(PointerPlace { at, on_bar: self.handle.is_under(point), icon_shows })
    }
}

impl AppState {
    /// Tell the bars whether their icons may grow now; one it changes draws
    /// again. Returns whether it changed any.
    pub(super) fn follow_magnify(&mut self) -> bool {
        let menu = self.flyout.visible && self.flyout.flyout.as_ref().is_some_and(WindowFlyout::is_held);
        let wanted = self.settings.effective.dock.magnification;
        let mode = magnify_mode(wanted, self.motion_scale, self.magnify_rest, menu || self.start.visible);
        let mut changed = false;
        for bar in &mut self.bars {
            if bar.bar.set_magnify(mode) {
                bar.handle.invalidate_all();
                changed = true;
            }
        }
        changed
    }

    /// The growth's next frame is due on the bar `window`, or the next look for
    /// a pointer between two icons. Returns whether `timer` was the growth's.
    pub(super) fn on_magnify_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != MAGNIFY_TIMER {
            return false;
        }
        let Some(bar) = self.bar_for(window) else {
            return false;
        };
        bar.handle.stop_timer(MAGNIFY_TIMER);
        let place = bar.pointer_place();
        bar.bar.look_between(place);
        // An icon drawn under a still pointer: no move may come before it leaves.
        if place.is_some_and(|place| place.on_bar) {
            bar.handle.hear_leave();
        }
        // Its frame arms the timer again while there is a reason to.
        if bar.bar.magnify_lags() {
            bar.handle.invalidate_all();
        } else {
            bar.arm_magnify_timer();
        }
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{magnify_mode, magnify_rest};
    use crate::render::MotionScale::{Full, Off, Reduced};
    use crate::ui::{Magnify, MagnifyRest};

    #[test]
    fn icons_grow_under_full_motion_alone_and_never_where_something_rests_them_or_under_a_menu() {
        assert_eq!(magnify_mode(true, Full, None, false), Magnify::On);
        assert_eq!(magnify_mode(true, Full, None, true), Magnify::Held, "Start or a menu is open: back once it closes");
        let software = Some(MagnifyRest::SoftwareRenderer);
        for (wanted, motion, rest) in [(false, Full, None), (true, Reduced, None), (true, Off, None), (true, Full, software)] {
            for held in [false, true] {
                assert_eq!(magnify_mode(wanted, motion, rest, held), Magnify::Off, "{wanted} {motion:?} {rest:?} {held}");
            }
        }
    }

    #[test]
    fn what_rests_the_icons_is_named_the_one_the_person_sees_first() {
        assert_eq!(magnify_rest(true, false, false, false), None);
        assert_eq!(magnify_rest(false, false, false, false), Some(MagnifyRest::WindowsAnimations));
        assert_eq!(magnify_rest(true, true, false, false), Some(MagnifyRest::EnergySaver));
        assert_eq!(magnify_rest(true, false, true, false), Some(MagnifyRest::ContrastTheme));
        assert_eq!(magnify_rest(true, false, false, true), Some(MagnifyRest::SoftwareRenderer));
        assert_eq!(magnify_rest(false, true, true, true), Some(MagnifyRest::ContrastTheme));
    }

    /// The function that begins with `name` in `source`, for what only a live
    /// window runs.
    fn body(source: &str, name: &str) -> String {
        let from = &source[source.find(name).expect("the function")..];
        from[..from.find("\n    }\n").expect("its end")].to_owned()
    }

    #[test]
    fn each_frame_is_stamped_once_over_and_arms_or_stops_the_timer_and_a_leave_says_where_the_pointer_is() {
        let draw = body(include_str!("bar_frame.rs"), "pub(super) fn draw(");
        let place = |text: &str| draw.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(place("draw_on(") < place("magnify_framed(") && place("magnify_framed(") < place("arm_magnify_timer()"));
        let routed = body(include_str!("pointer_input.rs"), "pub(super) fn on_bar_mouse_input(");
        assert!(routed.contains("on_leave(bar_instance.pointer_place(), event == MouseEvent::CaptureLost)"));
        let other = body(include_str!("bar_other_buttons.rs"), "pub(super) fn on_bar_other_button(");
        assert!(other.contains(".on_other_button(local, pressed)") && !other.contains("window_button_at("));
        assert!(body(include_str!("render_recovery.rs"), "pub(super) fn recover_render_device(").contains("self.read_motion_settings()"));
        let place = body(include_str!("magnify.rs"), "pub(super) fn pointer_place(");
        assert!(place.contains("on_bar: self.handle.is_under(point)") && place.contains("self.handle.is_under(on_screen(icon))"));
    }

    #[test]
    fn the_device_that_draws_is_asked_and_what_rests_the_icons_reaches_the_settings_window() {
        let read = body(include_str!("start_surface.rs"), "pub(super) fn read_motion_settings(");
        assert!(read.contains("(animations_enabled(), self.render_device.uses_software_renderer())"), "{read}");
        assert!(read.contains("magnify_rest(animates, calm, contrast_theme_on(), software)"), "{read}");
        assert!(read.contains("replace(&mut self.magnify_rest, rest)") && read.contains("self.refresh_settings_window()"), "{read}");
        let model = body(include_str!("settings_model.rs"), "pub(super) fn settings_model(");
        assert!(model.contains("magnify_rest: self.magnify_rest,"), "{model}");
    }
}
