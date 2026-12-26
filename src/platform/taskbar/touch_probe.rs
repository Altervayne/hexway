//! The looks behind the self-checks of what Hexway asks of Explorer without
//! a documented contract: whether Hexway's tray window is the one apps find
//! first after a take, whether Explorer's tray still names a window for the
//! taskbar list's calls, the probe icon sent through Hexway's own tray, and
//! what Explorer's tray commands for the desktop and the Run dialog opened.
//! Each look reports facts; the verdicts are the app's. A tray command found
//! to open nothing is not posted again this session: the chord goes instead.

// -- Std Imports --
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::UI::Shell::{
    NIF_GUID, NIF_STATE, NIM_ADD, NIM_DELETE, NOTIFY_ICON_STATE, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::GUID;

// -- Crate Imports --
use super::probe_place::{PlaceWatch, await_settled_first};
use super::probe_scene::first_tray_window;
use super::taskbar_state::hexway_tray_first;
use crate::platform::foreign::{class_of, is_desktop_window, window_process};
use crate::platform::most_recent_error_code;
use crate::platform::sent_rest::rest_answering_sent;
use crate::platform::tray::{ExplorerTray, clear_probe_look, explorer_taskband, noted_probe_look, own_probe_guid, trace_start};
use crate::platform::{SystemPanel, WindowHandle};
use crate::tray::{IconProbe, PROBE_STATE, PROBE_UID, ProbeCalls, ProbeLook, ProbePlace, ProbeReading, REQUEST_WAIT};

/// The longest a take waits for Hexway's tray window to come first, and how
/// often it looks meanwhile.
const FIRST_BOUND: Duration = Duration::from_secs(1);
const FIRST_POLL: Duration = Duration::from_millis(50);
/// The longest the probe waits for the tray to note what shell32 gave up
/// on, the longest the tray thread holds one of its payloads, and how often
/// it looks meanwhile.
const NOTES_BOUND: Duration = Duration::from_millis(REQUEST_WAIT as u64);
const NOTES_POLL: Duration = Duration::from_millis(50);

/// Explorer's tray commands are posted while this holds.
static TRAY_COMMANDS: AtomicBool = AtomicBool::new(true);
/// The tray command last posted, when, and whether the desktop was in front.
static POSTED: Mutex<Option<(SystemPanel, Instant, bool)>> = Mutex::new(None);

/// Wait, at most `FIRST_BOUND`, for Hexway's tray window to be the first
/// `Shell_TrayWnd`, the one apps find. Returns whether it is. The rest
/// answers what is sent to this thread meanwhile.
pub fn await_tray_first() -> bool {
    let began = Instant::now();
    loop {
        if hexway_tray_first() {
            return true;
        }
        let waited = began.elapsed();
        if waited >= FIRST_BOUND {
            return false;
        }
        rest_answering_sent(FIRST_POLL.min(FIRST_BOUND - waited));
    }
}

/// Whether Explorer's tray names a window of its own process in its
/// `TaskbandHWND` property, the one apps' badges are passed on to.
pub fn explorer_names_taskband() -> bool {
    ExplorerTray::default().find().and_then(explorer_taskband).is_some()
}

/// The probe's GUID as Windows takes it, from its wire order.
fn probe_identifier(guid: u128) -> GUID {
    let bytes = guid.to_le_bytes();
    let word = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let mut tail = [0u8; 8];
    tail.copy_from_slice(&bytes[8..]);
    GUID::from_values(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]), word(4), word(6), tail)
}

/// Send the probe icon through whichever tray is first, Hexway's once a take
/// holds it, once first place settled: a delete of any probe an earlier run
/// left, then the add, hidden and owned by `owner`, a rect request and the
/// delete. Then wait, at most `NOTES_BOUND`, for the tray to note what
/// shell32 gave up on waiting for, answering what is sent to this thread
/// meanwhile. Returns what the tray noted from the add on, how each call
/// came back, and whether Hexway's tray stayed first throughout; a probe
/// whose first place never settled is not sent. UI thread only; each call
/// waits on the tray thread, which waits, bounded, on Explorer.
pub(crate) fn probe_tray_icon(owner: WindowHandle) -> IconProbe {
    let guid = own_probe_guid();
    let window = owner.hwnd();
    let unsent = |place| IconProbe {
        owner: window.0 as usize as u32,
        guid,
        replied: [false, false],
        look: ProbeLook::new(),
        calls: ProbeCalls::default(),
        place,
    };
    if !await_settled_first() {
        return unsent(ProbePlace::Unsettled);
    }
    trace_start("probe place settled", String::new);
    let data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: PROBE_UID,
        uFlags: NIF_GUID | NIF_STATE,
        dwState: NOTIFY_ICON_STATE(PROBE_STATE),
        dwStateMask: NOTIFY_ICON_STATE(PROBE_STATE),
        guidItem: probe_identifier(guid),
        ..Default::default()
    };
    let identifier =
        NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: window, uID: PROBE_UID, guidItem: data.guidItem };
    // Each call's error is read right after it, for the trace.
    let failed = |done: bool| (!done).then(most_recent_error_code);
    let mut calls = ProbeCalls::default();
    let mut watch = PlaceWatch::start();
    // SAFETY: a correctly sized structure naming Hexway's own window, read
    // during each call only. Shell32 copies it into its message to the tray.
    let replied = unsafe {
        calls.cleanup = failed(Shell_NotifyIconW(NIM_DELETE, &data).as_bool());
        trace_start("old probe icon deleted", String::new);
        clear_probe_look();
        calls.first_at_add = first_tray_window();
        watch.look();
        let added = Shell_NotifyIconW(NIM_ADD, &data).as_bool();
        calls.add = failed(added);
        trace_start("probe icon added", String::new);
        watch.look();
        calls.rect = Shell_NotifyIconGetRect(&identifier).err().map(|error| error.code().0 as u32);
        trace_start("probe place read", String::new);
        watch.look();
        let deleted = Shell_NotifyIconW(NIM_DELETE, &data).as_bool();
        calls.delete = failed(deleted);
        trace_start("probe icon deleted", String::new);
        [added, deleted]
    };
    let began = Instant::now();
    let mut probe = loop {
        let probe = IconProbe { look: noted_probe_look(), calls, replied, ..unsent(ProbePlace::Held) };
        let waited = began.elapsed();
        if probe.reading() != ProbeReading::Pending || waited >= NOTES_BOUND {
            break probe;
        }
        rest_answering_sent(NOTES_POLL.min(NOTES_BOUND - waited));
    };
    probe.place = watch.end(probe.reading() != ProbeReading::AsSent);
    trace_start("probe answered", String::new);
    probe
}

// #################
// # Tray commands #
// #################

/// Whether Explorer's tray commands are still posted this session.
pub(in crate::platform) fn tray_commands_on() -> bool {
    TRAY_COMMANDS.load(Ordering::Relaxed)
}

/// Stop posting Explorer's tray commands for this session: the desktop and
/// the Run dialog open by their chords.
pub fn stop_tray_commands() {
    TRAY_COMMANDS.store(false, Ordering::Relaxed);
}

/// A tray command for `panel` was posted: note it, and whether the desktop
/// was in front, for its look.
pub(in crate::platform) fn note_tray_command(panel: SystemPanel) {
    if let Ok(mut posted) = POSTED.lock() {
        *posted = Some((panel, Instant::now(), desktop_in_front()));
    }
}

/// What the last tray command posted opened so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrayCommandLook {
    pub panel: SystemPanel,
    pub waited: Duration,
    /// The desktop was in front when it was posted, and is now.
    pub desktop_before: bool,
    pub desktop_now: bool,
    /// A dialog of Explorer's (`#32770`) is in front now.
    pub explorer_dialog_now: bool,
}

/// A look at the tray command last posted; `None` when none waits.
pub fn look_at_tray_command() -> Option<TrayCommandLook> {
    let (panel, posted_at, desktop_before) = (*POSTED.lock().ok()?)?;
    Some(TrayCommandLook {
        panel,
        waited: posted_at.elapsed(),
        desktop_before,
        desktop_now: desktop_in_front(),
        explorer_dialog_now: explorer_dialog_in_front(),
    })
}

/// The tray command's look is over.
pub fn end_tray_command_look() {
    if let Ok(mut posted) = POSTED.lock() {
        *posted = None;
    }
}

fn desktop_in_front() -> bool {
    // SAFETY: a parameterless query.
    let front = unsafe { GetForegroundWindow() };
    !front.0.is_null() && is_desktop_window(front.0 as isize)
}

/// Whether the window in front is a dialog of the process that owns
/// Explorer's tray window.
fn explorer_dialog_in_front() -> bool {
    // SAFETY: a parameterless query.
    let front = unsafe { GetForegroundWindow() };
    if front.0.is_null() || class_of(front) != "#32770" {
        return false;
    }
    let explorer = ExplorerTray::default().find().and_then(window_process);
    explorer.is_some() && window_process(front.0 as isize) == explorer
}
