//! Hexway's side of the screen tools: Hexspan, Hexpick and Hexsnap (its
//! input, capture, text, chip and delay in the `snap_` files), each opened by
//! its action, its side panel item, a routine step or its hotkey. A trigger,
//! unless refused, hides Hexway's own passing surfaces at once
//! (`before_grab`), waits for the desktop to compose without them, and grabs
//! every screen on the capture worker; with the frames back, one overlay per
//! screen shows them, and the one under the pointer takes the keyboard
//! (`session_host`). The overlays' input folds into the session and the tool
//! (`input`, with Hexpick's picks and its new freeze in `pick_input` and
//! `refreeze`). It ends on a copy or a pick, Esc, Close, Alt+F4, the hotkey
//! again, a lost focus or a change of screens (`cancel`), and the focus goes
//! back to the window the person was in; a close the person asked for fades
//! the bar first (`closing`, with the accents a new freeze and a pick light,
//! kept in `cues`). The bar's controls show tips (`tips`). While it is open
//! the bars hold still under it (`holds`). A launch of `hexpick.exe` hands
//! Hexway its tool as a verb (`module_verbs`). A recording runs from
//! Record on a held area to its chip in `recording`, its chrome outliving
//! the overlay; which window a draw or a pointer event is for is in
//! `window_routes`.

// Submodules.
mod active_tool;
mod before_grab;
mod cancel;
mod capture;
mod closing;
mod cues;
mod holds;
#[cfg(test)] mod hint_conformance_tests;
mod input;
mod key_actions;
mod module_verbs;
mod open_session;
mod overlay;
mod pick_input;
mod recording;
mod refreeze;
mod session_host;
mod snap_boxes;
mod snap_capture;
mod snap_chip;
mod snap_chip_edit;
pub(super) mod snap_chip_place;
mod snap_copy;
mod snap_cut;
mod snap_delay;
mod snap_elements;
mod snap_folder;
mod snap_fullscreen;
mod snap_held;
mod snap_history;
#[cfg(test)] mod snap_field_key_tests;
mod snap_input;
mod snap_lines;
mod snap_output;
pub(in crate::app::state) mod snap_save;
mod snap_start;
mod snap_take;
mod span_copy;
mod snap_text;
mod tips;
mod tool_lines;
mod window_routes;
mod worker_stops;

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
pub(in crate::app::state) use snap_output::{recordings_folder_name, write_history_master};
use crate::app::{history_writer::HistoryWriter, request_worker::{OutcomeQueue, outcome_queue}};
use crate::config::{
    CopyFormat, HexpickSettings, HexsnapSettings, HistoryNotSaved, HotkeyChord, HotkeySetting, RulerMode, RulerUnit,
};
use crate::platform::{ForeignWindow, WindowHandle};
use crate::render::{Error as RenderError, RenderDevice};
use crate::screen_tools::{Mode, Unit, Zoom};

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
    fn from_settings(settings: HexpickSettings) -> RulerStart {
        let ruler = settings.ruler;
        RulerStart {
            mode: match ruler.mode {
                RulerMode::Spacing => Mode::Spacing,
                RulerMode::Line => Mode::Line,
                RulerMode::Box => Mode::Box,
            },
            unit: unit_of(ruler.unit),
            snapping: ruler.snap,
            hotkey: chord_of(ruler.hotkey),
        }
    }
}

/// How Hexpick picks, and the hotkey that opens it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PickStart {
    pub(super) format: CopyFormat,
    /// Whether a pick goes to the clipboard.
    pub(super) copy_on_pick: bool,
    /// The side of the square of pixels a pick averages.
    pub(super) sample_size: u8,
    /// The loupe's zoom, for both tools.
    pub(super) zoom: Zoom,
    /// How many picks the history keeps; none when 0.
    pub(super) history_size: u32,
    pub(super) hotkey: Option<HotkeyChord>,
}

impl PickStart {
    /// Hexpick as its `[picker]` keys set it. The stored zoom is a cell size
    /// in DIPs, taken as the nearest step of the loupe's ladder.
    fn from_settings(settings: HexpickSettings) -> PickStart {
        let picker = settings.picker;
        PickStart {
            format: picker.copy_format,
            copy_on_pick: picker.copy_on_pick,
            sample_size: picker.sample_size,
            zoom: Zoom::nearest(picker.zoom),
            history_size: picker.history_size,
            hotkey: chord_of(picker.hotkey),
        }
    }
}

/// Both tools' starts as `settings` set them.
fn starts_of(settings: HexpickSettings) -> (RulerStart, PickStart) {
    (RulerStart::from_settings(settings), PickStart::from_settings(settings))
}

fn chord_of(setting: HotkeySetting) -> Option<HotkeyChord> {
    match setting {
        HotkeySetting::Chord(chord) => Some(chord),
        HotkeySetting::Off => None,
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
/// the session's overlays go before the workers.
pub(super) struct ScreenTool {
    session: Option<session_host::Session>,
    /// A recording from Record to its last outcome.
    recording: Option<recording::Recording>,
    /// Recorders let go of, finishing their files alone.
    finishing: Vec<recording::FinishingRecorder>,
    /// The lock, the sleep and a quit a recording's life hangs on.
    lifecycle: recording::Lifecycle,
    /// The sound sources a recording can take, as last read off the UI
    /// thread.
    sound_offers: recording::SoundOffers,
    snap_chip: snap_chip::SnapChip,
    /// The grab under way, from the trigger until its frames are back.
    waiting: Option<session_host::Waiting>,
    /// A new freeze under way inside an open session.
    refreezing: Option<capture::GrabTicket>,
    capture: Option<capture::CaptureWorker>,
    /// The picks waiting to be written to the history.
    history: Option<HistoryWriter>,
    /// The saves it could not make, for the UI thread to say.
    history_refusals: OutcomeQueue<HistoryNotSaved>,
    /// Each trigger's number, so a grab answered after its session is
    /// dropped.
    serial: u64,
    /// The run chip and the notices by the bars were hidden for the
    /// session, keeping what they say.
    chips_hidden: bool,
    /// The tip on the bar's controls.
    tip: tips::TipSide,
    ruler: RulerStart,
    picker: PickStart,
    /// How Hexsnap opens and saves; a capture's answers awaited, by serial,
    /// with the clipboard's; a delay counting down, and what it reopens.
    snap: snap_start::SnapStart,
    /// Writes to Hexsnap's state not yet answered: the kind, mode and loupe
    /// kept in memory win over the file until they are.
    snap_state_writes: u32,
    snap_output: Option<snap_output::SnapOutput>,
    snap_serial: u64,
    snap_pending: Option<snap_capture::PendingCapture>,
    snap_copied: Rc<Cell<snap_capture::CopyAnswer>>,
    /// Text mode's recognition awaited, by serial, with the clipboard's answer.
    snap_text: snap_text::SnapText,
    /// The controls inside apps asked of UI Automation, by session.
    snap_elements: snap_elements::SnapElements,
    snap_delay: Option<snap_delay::DelayRun>,
    snap_reopen: Option<snap_delay::Reopen>,
    /// In a module's own process, the window the person was in at its
    /// launch: the focus goes back there as its tool or last editor closes.
    pub(in crate::app::state) launch_return: Option<ForeignWindow>,
}

impl ScreenTool {
    /// The tools at their defaults: the side files are read as the app
    /// starts, and the tools take their starts from them then (`take_starts`).
    pub(super) fn new() -> ScreenTool {
        let (ruler, picker) = starts_of(HexpickSettings::default());
        ScreenTool {
            session: None,
            recording: None,
            finishing: Vec::new(),
            lifecycle: recording::Lifecycle::default(),
            sound_offers: recording::SoundOffers::default(),
            snap_chip: snap_chip::SnapChip::default(),
            waiting: None,
            refreezing: None,
            capture: None,
            history: None,
            history_refusals: outcome_queue(),
            serial: 0,
            chips_hidden: false,
            tip: tips::TipSide::default(),
            ruler,
            picker,
            snap: snap_start::read_snap_start(&HexsnapSettings::default()),
            snap_state_writes: 0,
            snap_output: None,
            snap_serial: 0,
            snap_pending: None,
            snap_copied: Rc::default(),
            snap_text: snap_text::SnapText::default(),
            snap_elements: snap_elements::SnapElements::default(),
            snap_delay: None,
            snap_reopen: None,
            launch_return: None,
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

    /// Whether `window` hears the pointer for a screen tool: an overlay,
    /// Hexsnap's chip, or a recording's bar.
    pub(super) fn hears(&self, window: WindowHandle) -> bool {
        self.owns(window) || self.snap_chip.owns(window) || self.recording.as_ref().is_some_and(|recording| recording.owns(window))
    }

    /// The chord that opens Hexsnap, when one is set.
    pub(super) fn snap_hotkey(&self) -> Option<HotkeyChord> {
        self.snap.hotkey
    }

    /// The chord that opens Hexspan, when one is set.
    pub(super) fn hotkey(&self) -> Option<HotkeyChord> {
        self.ruler.hotkey
    }

    /// The chord that opens Hexpick, when one is set.
    pub(super) fn pick_hotkey(&self) -> Option<HotkeyChord> {
        self.picker.hotkey
    }

    /// Take the three tools' starts from `settings` and Hexsnap's `snap`
    /// settings as the app starts, before any hotkey registers: nothing is
    /// registered anew here.
    pub(super) fn take_starts(&mut self, settings: HexpickSettings, snap: &HexsnapSettings) {
        (self.ruler, self.picker) = starts_of(settings);
        self.snap = snap_start::read_snap_start(snap);
    }

    /// Move every overlay's surface onto `render_device`; their frames go on
    /// it again once it replaces the old one.
    pub(super) fn rebind(&mut self, render_device: &RenderDevice) -> Result<(), RenderError> {
        let overlays = self.session.iter_mut().flat_map(|session| session.overlays.iter_mut());
        overlays.into_iter().try_for_each(|overlay| overlay.surface.rebind(render_device))?;
        self.snap_chip.rebind(render_device)?;
        self.recording.as_mut().map_or(Ok(()), |recording| recording.rebind(render_device))?;
        self.tip.rebind(render_device)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PickStart, RulerStart};
    use crate::config::{CopyFormat, HexpickSettings, HotkeyChord, HotkeySetting, RulerMode, RulerUnit};
    use crate::screen_tools::{Mode, Unit};

    fn ruler(hotkey: HotkeySetting) -> HexpickSettings {
        let mut settings = HexpickSettings::default();
        settings.ruler.mode = RulerMode::Line;
        settings.ruler.unit = RulerUnit::Dip;
        settings.ruler.snap = false;
        settings.ruler.hotkey = hotkey;
        settings
    }

    #[test]
    fn the_ruler_s_keys_set_how_hexspan_opens() {
        let start = RulerStart::from_settings(ruler(HotkeySetting::Off));
        assert_eq!((start.mode, start.unit, start.snapping), (Mode::Line, Unit::ScaledPixels, false));
        let mut settings = ruler(HotkeySetting::Off);
        settings.ruler.mode = RulerMode::Box;
        settings.ruler.unit = RulerUnit::Px;
        let px = RulerStart::from_settings(settings);
        assert_eq!((px.mode, px.unit), (Mode::Box, Unit::ScreenPixels));
    }

    #[test]
    fn the_hotkey_is_wanted_only_when_one_is_set() {
        assert_eq!(RulerStart::from_settings(ruler(HotkeySetting::Off)).hotkey, None, "none: nothing registers");
        let set = RulerStart::from_settings(ruler(HotkeySetting::Chord(HotkeyChord::DEFAULT)));
        assert_eq!(set.hotkey, Some(HotkeyChord::DEFAULT));
        let mut settings = HexpickSettings::default();
        assert_eq!(PickStart::from_settings(settings).hotkey, None, "Hexpick has none by default");
        settings.picker.hotkey = HotkeySetting::Chord(HotkeyChord::DEFAULT);
        assert_eq!(PickStart::from_settings(settings).hotkey, Some(HotkeyChord::DEFAULT));
    }

    #[test]
    fn hexpick_s_picker_keys_set_how_it_picks_and_the_zoom_opens_on_the_nearest_step() {
        let mut settings = HexpickSettings::default();
        let defaults = PickStart::from_settings(settings);
        assert_eq!((defaults.format, defaults.copy_on_pick, defaults.sample_size), (CopyFormat::Hex, true, 1));
        assert_eq!((defaults.zoom.cell_dips(), defaults.history_size), (8, 50));
        settings.picker.zoom = 14;
        settings.picker.copy_format = CopyFormat::Hsl;
        settings.picker.history_size = 0;
        let start = PickStart::from_settings(settings);
        assert_eq!((start.zoom.cell_dips(), start.format, start.history_size), (16, CopyFormat::Hsl, 0));
        settings.picker.zoom = 2;
        assert_eq!(PickStart::from_settings(settings).zoom.cell_dips(), 4, "a stored 2 opens on the smallest cell");
    }
}
