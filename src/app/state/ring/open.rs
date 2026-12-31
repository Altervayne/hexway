//! Opening the ring: at the pointer of the press, moved inwards when an edge
//! is near, the pointer following onto its centre.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::content::{RingItems, RingSubject};
use super::gate::{GateDesk, OpenFacts, hears_keys, may_open};
use super::opening::{OpeningDesk, open_in_order};
use super::pointer::PointerJump;
use super::steer::{RingPlace, RingPress, Steering};
use crate::app::state::AppState;
use crate::app::state::start_hotkey::screen_under;
use crate::config::{HotkeyChord, HotkeySetting, MouseChord};
use crate::error::Error;
use crate::platform::{
    Foreground, HotkeyPress, PhysicalPoint, PhysicalSize, RingKeysHook, ScreenRectangle, Window, WindowHandle,
    accepts_messages, create_ring_window, cursor_position, double_click_rect, double_click_time, exclusive_fullscreen_front, foreground, foreign_window,
    front_window, fullscreen_app_front, mask_hotkey_modifiers, milliseconds_since_boot, other_overlay_shows, set_capture_exclusion,
    set_cursor_position,
};
use crate::ring::Shape;
use crate::render::{LogicalPoint, Presence, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::screen_tools::DoubleClick;
use crate::ui::motion::MENU;

/// What was pressed to open a ring.
#[derive(Clone, Copy, Debug)]
pub(super) enum Opener {
    /// The shortcut, as it is set now.
    Shortcut(Option<HotkeyChord>),
    /// The side button.
    SideButton,
    /// The click with keys held, which may still be down.
    Click,
}

/// A ring's window over one whole screen, its surface, and the ring in it.
/// Field order is drop order: the surface goes before the window.
pub(in crate::app::state) struct RingWindow {
    pub(in crate::app::state) handle: WindowHandle,
    pub(in crate::app::state) surface: WindowSurface,
    pub(super) steering: Steering,
    pub(super) subject: RingSubject,
    /// The DPI the window was made at; another one closes the ring.
    pub(super) dpi: u32,
    pub(super) window: Window,
}

impl RingWindow {
    /// A hidden ring showing `subject` as `items` over the screen at `bounds`,
    /// and how far the pointer is to move onto its centre. It is left out of
    /// captures while the screen is `recorded`.
    fn new(
        render_device: &RenderDevice,
        bounds: ScreenRectangle,
        (shape, size): (Shape, f64),
        (subject, items): (RingSubject, RingItems),
        press: RingPress,
        recorded: bool,
    ) -> Result<(RingWindow, PhysicalPoint), Error> {
        let window = create_ring_window(bounds)?;
        if recorded && !set_capture_exclusion(&window, true) {
            eprintln!("hexway: Windows could not leave the quick ring out of screen captures");
        }
        let handle = window.handle();
        let dpi = handle.dpi();
        let pixels = PhysicalSize { width: bounds.width().max(1) as u32, height: bounds.height().max(1) as u32 };
        let surface = render_device.create_window_surface(handle, pixels, dpi, SurfaceOpacity::Translucent)?;
        let place = RingPlace { bounds, scale: f64::from(dpi) / 96.0, shape, size };
        let double_click = DoubleClick { within: double_click_time(), apart: double_click_rect() };
        let (steering, shift) = Steering::new(items, place, press, double_click);
        Ok((RingWindow { handle, surface, steering, subject, dpi, window }, shift))
    }

    /// Whether a mouse button that went down on it is still down.
    pub(in crate::app::state) fn button_down(&self) -> bool {
        self.steering.button_down()
    }

    /// Move the pointer by `shift`, what the hand moved meanwhile kept, or
    /// have the aim shift when Windows refuses.
    pub(super) fn jump_pointer(&mut self, shift: PhysicalPoint) {
        let at = Duration::from_millis(milliseconds_since_boot());
        let from = cursor_position()
            .filter(|now| set_cursor_position(PhysicalPoint { x: now.x + shift.x, y: now.y + shift.y }));
        match from {
            Some(from) => self.steering.pointer_jumped(PointerJump { at, from, shift }),
            None => self.steering.move_refused(shift),
        }
    }
}

impl AppState {
    /// The ring's shortcut was pressed: a ring opens, held until the shortcut
    /// comes up, or the one open closes.
    pub(in crate::app::state) fn on_ring_shortcut(&mut self, press: HotkeyPress) {
        let shortcut = self.ring_shortcut();
        // Before anything that takes time, as the modifiers may be let go any
        // moment. An open ring's hook did it already, unless it is not in yet.
        shortcut.into_iter().for_each(mask_hotkey_modifiers);
        self.ring_pressed((press.at, press.pointer), Opener::Shortcut(shortcut));
    }

    /// The ring's shortcut as it is set now.
    fn ring_shortcut(&self) -> Option<HotkeyChord> {
        match self.settings.effective.ring.hotkey {
            HotkeySetting::Chord(chord) => Some(chord),
            HotkeySetting::Off => None,
        }
    }

    /// `opener` went down `at` a moment with the pointer at `pointer`: the
    /// ring open closes, or one opens when it may.
    pub(super) fn ring_pressed(&mut self, (at, pointer): (Duration, PhysicalPoint), opener: Opener) {
        if let Some(ring) = &mut self.ring.open {
            let answer = ring.steering.press_again(at);
            return self.carry_out_ring(answer);
        }
        if self.ring_may_open(opener) {
            self.open_ring((at, pointer), opener);
        }
    }

    /// Whether `opener` may open a ring now. A mouse press is the app's
    /// while any fullscreen app is in front.
    fn ring_may_open(&self, opener: Opener) -> bool {
        let fullscreen = match opener {
            Opener::Shortcut(_) => exclusive_fullscreen_front(),
            Opener::SideButton | Opener::Click => fullscreen_app_front(),
        };
        may_open(OpenFacts::at(self, fullscreen))
    }

    /// Open a ring for a press of `opener` made `at` a moment with the pointer
    /// at `pointer`.
    fn open_ring(&mut self, (at, pointer): (Duration, PhysicalPoint), opener: Opener) {
        let monitors = self.settings.screens.iter().map(|screen| &screen.monitor);
        let Some(bounds) = screen_under(monitors, pointer).map(|monitor| monitor.bounds) else {
            return;
        };
        let front = foreground();
        let window = match front {
            Foreground::Window(bits) => foreign_window(bits),
            _ => None,
        };
        let lets_keys = hears_keys(front, window, accepts_messages);
        let (shortcut, by_button) = match opener {
            Opener::Shortcut(shortcut) => (shortcut, false),
            // It closes the ring all the same.
            Opener::SideButton | Opener::Click => (self.ring_shortcut(), true),
        };
        let click = match opener {
            Opener::Click => self.settings.effective.ring.mouse_click.chord(),
            _ => None,
        };
        let press = RingPress { at, pointer, front: front_window(), by_button };
        open_in_order(&mut Opening { app: self, bounds, press, shortcut, click }, lets_keys);
        self.follow_side_gate();
        // Last: the ring already shows, and no answer is waited for.
        self.look_up_ring_items();
    }

    /// Hear the ring's keys from now on, `by_shortcut` when `shortcut` opened
    /// it, `click` when that did. Returns whether they can be.
    fn hook_ring_keys(&mut self, shortcut: Option<HotkeyChord>, by_shortcut: bool, click: Option<MouseChord>) -> bool {
        let host = self.host.handle();
        self.ring.keys.get_or_insert_with(|| RingKeysHook::new(host.worker_poster())).open(shortcut, by_shortcut, click)
    }
}

impl GateDesk for AppState {
    fn is_module(&self) -> bool {
        self.role.is_module()
    }

    fn own_screen_tool(&self) -> bool {
        self.screen_tool.holds_bars()
    }

    fn other_screen_tool(&self) -> bool {
        other_overlay_shows()
    }

    fn recording_shortcut(&self) -> bool {
        AppState::recording_shortcut(self)
    }

    fn device_lost(&self) -> bool {
        self.render_device_lost
    }

    fn displays_settling(&self) -> bool {
        self.topology_settling
    }

    fn quitting(&self) -> bool {
        self.screen_tool.quitting()
    }
}

/// A ring being opened over the screen at `bounds`.
struct Opening<'a> {
    app: &'a mut AppState,
    bounds: ScreenRectangle,
    press: RingPress,
    shortcut: Option<HotkeyChord>,
    /// The click that opens it, when one does.
    click: Option<MouseChord>,
}

impl OpeningDesk for Opening<'_> {
    fn hook_keys(&mut self) -> bool {
        self.app.hook_ring_keys(self.shortcut, !self.press.by_button, self.click)
    }

    fn make_ring(&mut self) -> Option<PhysicalPoint> {
        let ring = &self.app.settings.effective.ring;
        let look = (ring.shape, ring.size.scale());
        // It fades in where it is: nothing slides under a pointer aiming.
        let entry = Presence::ShowFrom { offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: MENU.enter };
        let motion = self.app.exit_motion();
        let recorded = self.app.screen_tool.recording_runs();
        let subject = RingSubject { records: self.app.settings.session.store().ring().clone(), ..RingSubject::default() };
        let items = self.app.ring_items(&subject.records, &subject.probed);
        let made = RingWindow::new(&self.app.render_device, self.bounds, look, (subject, items), self.press, recorded)
            .and_then(|(mut ring, shift)| {
                ring.surface.set_presence(entry, motion)?;
                Ok((ring, shift))
            });
        match made {
            Ok((ring, shift)) => {
                self.app.ring.open = Some(ring);
                Some(shift)
            }
            Err(error) => {
                self.app.note_render_failure("the quick ring could not open", &error);
                None
            }
        }
    }

    fn draw_ring(&mut self) -> bool {
        self.app.draw_ring();
        self.app.ring.open.is_some()
    }

    fn show_ring(&mut self) {
        if let Some(ring) = &self.app.ring.open {
            ring.window.show();
        }
    }

    fn jump_pointer(&mut self, shift: PhysicalPoint) {
        if let Some(ring) = &mut self.app.ring.open {
            ring.jump_pointer(shift);
        }
    }

    fn stand_open(&mut self) {
        if let Some(ring) = &mut self.app.ring.open {
            let answer = ring.steering.stand_open();
            self.app.carry_out_ring(answer);
        }
    }

    fn let_keys_go(&mut self) {
        self.app.ring.let_keys_go();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::screen_under;
    use crate::platform::{Monitor, PhysicalPoint, ScreenRectangle};

    fn monitor(name: &str, bounds: ScreenRectangle, dpi: u32) -> Monitor {
        Monitor { device_name: name.to_owned(), bounds, work_area: bounds, dpi, is_primary: name == "main" }
    }

    #[test]
    fn the_ring_opens_on_the_screen_its_pointer_is_on_edges_included() {
        let left = monitor("left", ScreenRectangle { left: -2560, top: -200, right: 0, bottom: 1240 }, 144);
        let main = monitor("main", ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 }, 96);
        let screens = [left, main];
        let under = |x, y| screen_under(screens.iter(), PhysicalPoint { x, y }).map(|monitor| monitor.device_name.as_str());
        assert_eq!(under(-1, 0), Some("left"));
        assert_eq!(under(0, 0), Some("main"));
        assert_eq!(under(1919, 1079), Some("main"));
        assert_eq!(under(-2560, -200), Some("left"));
        assert_eq!(under(1920, 500), None, "past every screen");
    }
}
