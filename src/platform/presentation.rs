//! Whether the person is presenting, read only and as Windows says it:
//! Windows' presentation mode, as its notification state reports, or a
//! screen duplicated onto another, which a display source driving two or
//! more active monitors shows. A fullscreen window is not presenting: bars
//! already step aside for it. The notification state can take Windows
//! seconds while Explorer is frozen, so its own thread asks for it
//! (`state_reader`); every function here comes back at once or within a short
//! bound, and says what it takes for true when no answer came. A state that is
//! none of Windows' own reads as neither presenting nor fullscreen.

// Submodules.
#[cfg(test)]
mod delivery_bench;
mod state_asks;
mod state_reader;
#[cfg(test)]
mod state_reader_tests;

// -- Windows Imports --
use windows::Win32::Graphics::Gdi::{
    DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICEW, EnumDisplayDevicesW,
};
use windows::Win32::UI::Shell::{
    QUERY_USER_NOTIFICATION_STATE, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_BUSY, QUNS_NOT_PRESENT,
    QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use self::state_asks::presents;
use self::state_reader::{StateReader, query_windows};
use super::fullscreen_front::front_may_be_exclusive;
use super::worker_wakeup::WorkerPoster;

#[cfg(test)]
pub(crate) use self::delivery_bench::hear_presenting;

/// This process's reader of the notification state.
static READER: StateReader = StateReader::new(query_windows);

/// The most display sources and monitors per source read.
const MOST_DEVICES: u32 = 32;

/// Whether one of the sources drives two or more active monitors.
fn duplicated(active_per_source: &[usize]) -> bool {
    active_per_source.iter().any(|count| *count >= 2)
}

fn display_device(parent: PCWSTR, index: u32) -> Option<DISPLAY_DEVICEW> {
    let mut device = DISPLAY_DEVICEW {
        cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
        ..DISPLAY_DEVICEW::default()
    };
    // SAFETY: `device` is sized in its `cb`; `parent` is null or a
    // NUL-terminated device name that outlives the call.
    unsafe { EnumDisplayDevicesW(parent, index, &mut device, 0) }.as_bool().then_some(device)
}

/// How many active monitors each source on the desktop drives. Windows keeps
/// the list itself: no other program is asked, so any thread may read it.
fn active_monitors_per_source() -> Vec<usize> {
    let mut counts = Vec::new();
    for index in 0..MOST_DEVICES {
        let Some(source) = display_device(PCWSTR::null(), index) else {
            break;
        };
        if source.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != DISPLAY_DEVICE_ATTACHED_TO_DESKTOP {
            continue;
        }
        let name = source.DeviceName;
        let active = (0..MOST_DEVICES)
            .map_while(|monitor| display_device(PCWSTR(name.as_ptr()), monitor))
            .filter(|monitor| monitor.StateFlags & DISPLAY_DEVICE_ACTIVE == DISPLAY_DEVICE_ACTIVE)
            .count();
        counts.push(active);
    }
    counts
}

/// Ask Windows whether the person presents, and wait for nothing: `poster`
/// hears `PresentingRead` when that changed, and `presenting_last` then says
/// it.
pub fn ask_presenting(poster: WorkerPoster) {
    READER.ask(poster);
}

/// Whether the person is presenting as Windows last answered, or a screen is
/// duplicated now. Never waits; not presenting before any answer.
pub fn presenting_last() -> bool {
    READER.last().is_some_and(presents) || duplicated(&active_monitors_per_source())
}

/// Whether the person is presenting now, or a screen is duplicated, for what
/// a presented screen must not show. It waits a short bounded time.
pub fn presenting_now() -> bool {
    duplicated(&active_monitors_per_source()) || presents_now(READER.now(), || READER.last())
}

/// As `presenting_now`, by Windows' last answer and with no wait, for a
/// caller whose window asked as it opened.
pub fn presenting_known() -> bool {
    duplicated(&active_monitors_per_source()) || presents_now(None, || READER.last())
}

/// Whether the person presents by the state read `now`; with no answer, by
/// the `last` one, and with none ever they do: what stays hidden for no
/// reason costs less than what an audience sees.
fn presents_now(
    now: Option<QUERY_USER_NOTIFICATION_STATE>,
    last: impl FnOnce() -> Option<QUERY_USER_NOTIFICATION_STATE>,
) -> bool {
    now.or_else(last).is_none_or(presents)
}

/// Whether an app runs in exclusive fullscreen, as its notification state
/// says: a top-most window over it would knock it out of its mode.
pub(super) fn exclusive_fullscreen_now() -> bool {
    exclusive_fullscreen_read().0
}

/// What the shell's notification state says, for the error stream: whether
/// an app is in exclusive fullscreen, and the state's name. It waits a short
/// bounded time, so it is for the UI thread, never a hook.
pub fn exclusive_fullscreen_read() -> (bool, &'static str) {
    let state = READER.now();
    (exclusive_in(state, front_may_be_exclusive), state.map_or("unanswered", state_name))
}

/// Whether `state` is an app in exclusive fullscreen. With no answer, a
/// window in front that `may_be` one by its place and its frame is taken for
/// one.
fn exclusive_in(state: Option<QUERY_USER_NOTIFICATION_STATE>, may_be: impl FnOnce() -> bool) -> bool {
    state.map_or_else(may_be, is_d3d_exclusive)
}

/// The name of a notification `state`.
fn state_name(state: QUERY_USER_NOTIFICATION_STATE) -> &'static str {
    match state {
        QUNS_NOT_PRESENT => "not present",
        QUNS_BUSY => "busy",
        QUNS_RUNNING_D3D_FULL_SCREEN => "d3d fullscreen",
        QUNS_PRESENTATION_MODE => "presentation mode",
        QUNS_ACCEPTS_NOTIFICATIONS => "accepts notifications",
        QUNS_QUIET_TIME => "quiet time",
        QUNS_APP => "app",
        _ => "unknown",
    }
}

/// Whether `state` is an app in exclusive Direct3D fullscreen. A borderless
/// fullscreen window, a presentation and a busy screen are not.
fn is_d3d_exclusive(state: QUERY_USER_NOTIFICATION_STATE) -> bool {
    state == QUNS_RUNNING_D3D_FULL_SCREEN
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{duplicated, exclusive_in, is_d3d_exclusive, presents_now};
    use windows::Win32::UI::Shell::{
        QUERY_USER_NOTIFICATION_STATE, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
        QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
    };

    #[test]
    fn only_exclusive_direct3d_fullscreen_is_exclusive() {
        assert!(is_d3d_exclusive(QUNS_RUNNING_D3D_FULL_SCREEN));
        for state in [QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_APP, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_NOT_PRESENT, QUNS_QUIET_TIME] {
            assert!(!is_d3d_exclusive(state), "{state:?}");
        }
    }

    #[test]
    fn with_no_answer_only_an_app_covering_its_screen_is_taken_for_exclusive() {
        assert!(exclusive_in(None, || true), "a game may be in front: nothing goes over it");
        assert!(!exclusive_in(None, || false), "nothing can be exclusive: it opens");
        let asked = || panic!("an answer needs no second opinion");
        assert!(exclusive_in(Some(QUNS_RUNNING_D3D_FULL_SCREEN), asked));
        assert!(!exclusive_in(Some(QUNS_BUSY), asked), "a borderless fullscreen app");
        assert!(!exclusive_in(Some(QUERY_USER_NOTIFICATION_STATE(0)), asked), "none of Windows' states");
    }

    #[test]
    fn with_no_answer_the_last_one_says_who_presents_and_with_none_ever_they_do() {
        let (presenting, busy) = (Some(QUNS_PRESENTATION_MODE), Some(QUNS_BUSY));
        assert!(presents_now(presenting, || busy) && !presents_now(busy, || presenting), "the answer goes first");
        assert!(presents_now(None, || presenting) && !presents_now(None, || busy));
        assert!(presents_now(None, || None), "nothing known: no recent file is shown, no window opens");
        assert!(!presents_now(Some(QUERY_USER_NOTIFICATION_STATE(0)), || presenting), "none of Windows' states");
    }

    #[test]
    fn a_source_on_two_monitors_is_a_duplicate_and_extended_screens_are_not() {
        assert!(duplicated(&[2]));
        assert!(duplicated(&[1, 3]));
        assert!(!duplicated(&[1, 1, 1]));
        assert!(!duplicated(&[]));
        assert!(!duplicated(&[0, 1]));
    }
}
