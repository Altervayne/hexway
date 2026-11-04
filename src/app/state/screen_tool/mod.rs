//! Hexway's side of the screen tools: Hexspan opened by its action, its side
//! panel item, a routine step or its hotkey. A trigger, unless refused,
//! hides Hexway's own passing surfaces at once (`before_grab`), waits for
//! the desktop to compose without them,
//! and grabs every screen on the capture worker; with the frames back, one
//! overlay per screen shows them, and the one under the pointer takes the
//! keyboard (`session_host`). The overlays' input folds into the session and
//! the tool (`input`). It ends on a copy, Esc, Close, Alt+F4, the hotkey
//! again, a lost focus or a change of screens (`cancel`), and the focus goes
//! back to the window the person was in. While it is open the bars hold
//! still under it (`holds`).

// Submodules.
mod before_grab;
mod cancel;
mod capture;
mod holds;
mod input;
mod overlay;
mod session_host;

// -- Crate Imports --
use crate::config::{
    HotkeyChord, HotkeySetting, RulerMode, RulerSettings, RulerUnit, hexpick_settings_paths, read_ruler_settings,
};
use crate::platform::WindowHandle;
use crate::render::{Error as RenderError, RenderDevice};
use crate::screen_tools::{Mode, Unit};

/// How Hexspan opens, and the hotkey that opens it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RulerStart {
    pub(super) mode: Mode,
    pub(super) unit: Unit,
    pub(super) snapping: bool,
    pub(super) hotkey: Option<HotkeyChord>,
}

impl RulerStart {
    /// Hexspan as Hexpick's `[ruler]` keys set it.
    fn from_settings(ruler: RulerSettings) -> RulerStart {
        RulerStart {
            mode: match ruler.mode {
                RulerMode::Spacing => Mode::Spacing,
                RulerMode::Line => Mode::Line,
                RulerMode::Box => Mode::Box,
            },
            unit: unit_of(ruler.unit),
            snapping: ruler.snap,
            hotkey: match ruler.hotkey {
                HotkeySetting::Chord(chord) => Some(chord),
                HotkeySetting::Off => None,
            },
        }
    }

    /// Read Hexpick's `settings.ini` now, writing nothing: its defaults where
    /// it is absent or cannot be read.
    pub(super) fn read() -> RulerStart {
        RulerStart::from_settings(read_ruler_settings(hexpick_settings_paths().as_ref()))
    }
}

/// The unit Hexpick's file names, as the ruler reads in it.
fn unit_of(unit: RulerUnit) -> Unit {
    match unit {
        RulerUnit::Px => Unit::ScreenPixels,
        RulerUnit::Dip => Unit::ScaledPixels,
    }
}

/// What `AppState` keeps for the screen tools. Field order is drop order:
/// the session's overlays go before the worker.
pub(super) struct ScreenTool {
    session: Option<session_host::Session>,
    /// The grab under way, from the trigger until its frames are back.
    waiting: Option<session_host::Waiting>,
    capture: Option<capture::CaptureWorker>,
    /// Each trigger's number, so a grab answered after its session is
    /// dropped.
    serial: u64,
    /// The run chip and the notices by the bars were hidden for the
    /// session, keeping what they say.
    chips_hidden: bool,
    ruler: RulerStart,
}

impl ScreenTool {
    pub(super) fn new() -> ScreenTool {
        ScreenTool {
            session: None,
            waiting: None,
            capture: None,
            serial: 0,
            chips_hidden: false,
            ruler: RulerStart::read(),
        }
    }

    /// Whether a session is open or its grab under way: the bars hold still.
    pub(super) fn holds_bars(&self) -> bool {
        self.session.is_some() || self.waiting.is_some()
    }

    /// Whether `window` is one of the session's overlays.
    pub(super) fn owns(&self, window: WindowHandle) -> bool {
        self.session.as_ref().is_some_and(|session| session.overlays.iter().any(|overlay| overlay.handle == window))
    }

    /// The chord that opens Hexspan, when one is set.
    pub(super) fn hotkey(&self) -> Option<HotkeyChord> {
        self.ruler.hotkey
    }

    /// Move every overlay's surface onto `render_device`; their frames go on
    /// it again once it replaces the old one.
    pub(super) fn rebind(&mut self, render_device: &RenderDevice) -> Result<(), RenderError> {
        let overlays = self.session.iter_mut().flat_map(|session| session.overlays.iter_mut());
        overlays.into_iter().try_for_each(|overlay| overlay.surface.rebind(render_device))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::RulerStart;
    use crate::config::{HotkeyChord, HotkeySetting, RulerMode, RulerSettings, RulerUnit};
    use crate::screen_tools::{Mode, Unit};

    fn ruler(hotkey: HotkeySetting) -> RulerSettings {
        RulerSettings { mode: RulerMode::Line, unit: RulerUnit::Dip, snap: false, hotkey }
    }

    #[test]
    fn hexpick_s_ruler_keys_set_how_hexspan_opens() {
        let start = RulerStart::from_settings(ruler(HotkeySetting::Off));
        assert_eq!((start.mode, start.unit, start.snapping), (Mode::Line, Unit::ScaledPixels, false));
        let px = RulerStart::from_settings(RulerSettings { mode: RulerMode::Box, unit: RulerUnit::Px, ..ruler(HotkeySetting::Off) });
        assert_eq!((px.mode, px.unit), (Mode::Box, Unit::ScreenPixels));
    }

    #[test]
    fn the_hotkey_is_wanted_only_when_one_is_set() {
        assert_eq!(RulerStart::from_settings(ruler(HotkeySetting::Off)).hotkey, None, "none: nothing registers");
        let set = RulerStart::from_settings(ruler(HotkeySetting::Chord(HotkeyChord::DEFAULT)));
        assert_eq!(set.hotkey, Some(HotkeyChord::DEFAULT));
    }
}
