//! The Windows taskbar's auto-hide setting, read and set through the shell
//! (`ABM_GETSTATE`, `ABM_SETSTATE`). The shell waits on Explorer with no
//! limit, so every call goes through one thread (`state_line.rs`) and its
//! caller waits at most `TASKBAR_CALL_BOUND`: a busy Explorer reads as unknown, and
//! a set it holds up still lands later, in order. The shell answers through
//! whichever tray window comes first: while that is Hexway's own, its answer
//! cannot be trusted as Explorer's, so the state reads as unknown; and the
//! tray's own threads never ask at all, since Hexway's tray window waits on
//! them. What must hold is looked at again just before each call is made. A
//! call Explorer fails answers 0, which is also a state, so a read counts
//! only when the same taskbar of the same Explorer was there before and
//! after it.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::LPARAM;
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::state_calls::{CallEnd, StateCall};
use super::state_line::StateLine;
use super::windows_taskbar::windows_taskbar_windows;
use crate::platform::explorer_quit::QUIT;
use crate::platform::tray::TRAY_THREAD_NAMES;

/// The longest a caller waits for Explorer to answer a read or take a set.
pub const TASKBAR_CALL_BOUND: Duration = Duration::from_secs(2);

/// Every read and set of this process, in order.
static LINE: StateLine = StateLine::new(make_call);

/// Whether the calling thread is one of the tray's own.
fn on_tray_thread() -> bool {
    std::thread::current().name().is_some_and(|name| TRAY_THREAD_NAMES.contains(&name))
}

/// Whether the first `Shell_TrayWnd`, the one the shell asks, is Hexway's.
pub(super) fn hexway_tray_first() -> bool {
    // SAFETY: a static class name; finds the window the shell would ask.
    let Ok(first) = (unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }) else {
        return false;
    };
    let mut owner = 0;
    // SAFETY: a window the system just named, and an out process id; reads
    // this process's id.
    unsafe {
        GetWindowThreadProcessId(first, Some(&mut owner));
        owner == GetCurrentProcessId()
    }
}

/// The Windows taskbar's `ABM_GETSTATE` bits (auto-hide, always on top), or
/// `None` while Explorer shows no taskbar to ask, does not answer in time,
/// or Hexway's own tray window would answer for it, or once a quit found
/// Explorer silent.
pub fn taskbar_state() -> Option<u32> {
    if on_tray_thread() || QUIT.silent() || !explorer_would_answer() {
        return None;
    }
    match LINE.ask(StateCall::Read, TASKBAR_CALL_BOUND) {
        Some(CallEnd::Made(bits)) => bits,
        Some(CallEnd::Replaced) => None,
        None => {
            QUIT.note_unanswered();
            None
        }
    }
}

/// Set the Windows taskbar's auto-hide bits to `bits`: the person's own
/// "Automatically hide the taskbar", which Explorer keeps. Only a read tells
/// whether it landed: one Explorer does not take in time lands later, unless
/// a newer set takes its place first. Once a quit found Explorer silent, the
/// set is left on its way and not waited for.
pub fn set_taskbar_state(bits: u32) {
    if on_tray_thread() {
        return;
    }
    let bound = if QUIT.silent() { Duration::ZERO } else { TASKBAR_CALL_BOUND };
    if LINE.ask(StateCall::Set(bits), bound).is_none() {
        QUIT.note_unanswered();
    }
}

/// Whether the shell would ask Explorer's taskbar for its state.
fn explorer_would_answer() -> bool {
    !windows_taskbar_windows().is_empty() && !hexway_tray_first()
}

/// The main window of Explorer's taskbar and its process, while the shell
/// would ask it.
fn asked_taskbar() -> Option<(isize, u32)> {
    let (window, process) = windows_taskbar_windows().into_iter().next()?;
    (!hexway_tray_first()).then_some((window.0 as isize, process))
}

/// What `read` answers, when `asked` names one taskbar, the same before and
/// after it.
fn read_of_one<Taskbar: PartialEq>(mut asked: impl FnMut() -> Option<Taskbar>, read: impl FnOnce() -> u32) -> Option<u32> {
    let before = asked()?;
    let bits = read();
    (asked() == Some(before)).then_some(bits)
}

/// Make `call`, on the line's thread, when what it needs still holds.
fn make_call(call: StateCall) -> Option<u32> {
    let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    match call {
        StateCall::Read => read_of_one(asked_taskbar, || {
            // SAFETY: a correctly sized APPBARDATA; the answer is the state bits.
            unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 & 3 }
        }),
        StateCall::Set(bits) => {
            let (main, _) = windows_taskbar_windows().into_iter().next()?;
            data.hWnd = main;
            data.lParam = LPARAM(bits as isize);
            // SAFETY: a correctly sized APPBARDATA naming Explorer's taskbar.
            unsafe {
                SHAppBarMessage(ABM_SETSTATE, &mut data);
            }
            None
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::read_of_one;

    #[test]
    fn a_read_counts_only_when_the_same_taskbar_was_there_before_and_after() {
        let read_with = |looks: [Option<(isize, u32)>; 2]| {
            let mut looks = looks.into_iter();
            read_of_one(|| looks.next().flatten(), || 0)
        };
        assert_eq!(read_with([Some((1, 7)), Some((1, 7))]), Some(0), "auto-hide is off");
        assert_eq!(read_with([Some((1, 7)), None]), None, "Explorer ended meanwhile");
        assert_eq!(read_with([Some((1, 7)), Some((1, 8))]), None, "another Explorer's");
        assert_eq!(read_with([Some((1, 7)), Some((2, 7))]), None, "another taskbar window");
        assert_eq!(read_of_one(|| None::<u32>, || panic!("nothing to ask")), None);
    }
}
