//! The guardian's hidden host and its one wait. The host is a program host
//! under the guardian's names, so a setup finds it, posts its quit request
//! to it, and waits on its process like any program's; and the Hexway it
//! watches posts it `Hexway.GuardianReleased` after each give-back. The
//! wait sleeps on the watched Hexway's end, the host's queue and, while one
//! is shown, the thread of the question about a hang, in one
//! `MsgWaitForMultipleObjects`, until the next look at Hexway's threads is
//! due, so the guardian costs nothing between looks. Every message it does
//! not act on is dispatched.

// -- Std Imports --
use std::cell::Cell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM};
use windows::Win32::System::Threading::INFINITE;
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, DispatchMessageW, MSG, MSGFLT_ALLOW, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
    PostMessageW, QS_ALLINPUT, RegisterWindowMessageW,
};
use windows::core::w;

// -- Crate Imports --
use super::hang_question::HangQuestion;
use super::watched_hexway::WatchedHexway;
use crate::platform::Error;
use crate::platform::program_identity::GUARDIAN;
use crate::platform::quit_for_setup::is_quit_for_setup;
use crate::platform::taskbar_created::matches_registered_message;
use crate::platform::window::Window;
use crate::platform::window_roles::host_window_of;

static RELEASED_MESSAGE: OnceLock<u32> = OnceLock::new();

/// The registered message a Hexway posts its guardian after a give-back.
fn released_message() -> u32 {
    // SAFETY: registers (or looks up) a named message; the string is static.
    *RELEASED_MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("Hexway.GuardianReleased")) })
}

/// Post "released" to the guardian host whose raw bits are `host`. Returns
/// whether it was posted.
pub(super) fn post_released(host: isize) -> bool {
    let host = HWND(host as *mut core::ffi::c_void);
    // SAFETY: only posts; a host gone meanwhile fails the post.
    unsafe { PostMessageW(Some(host), released_message(), WPARAM(0), LPARAM(0)) }.is_ok()
}

/// What woke the guardian.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardWake {
    /// The watched Hexway ended, or its end can no longer be waited on.
    HexwayEnded,
    /// The Hexway gave the taskbar back.
    Released,
    /// A setup or the uninstaller asked the guardian to quit.
    QuitAsked,
    /// The next look at Hexway's threads is due.
    LookDue,
    /// The question about a hang has its answer.
    Answered,
}

/// The milliseconds left until `at`, never the infinite wait.
fn milliseconds_until(at: Instant) -> u32 {
    let left = at.saturating_duration_since(Instant::now()).as_millis();
    u32::try_from(left).unwrap_or(INFINITE).min(INFINITE - 1)
}

/// What a drained queue held for the guardian: a release before a quit
/// request, nothing for every other message.
fn wake_of(released: bool, quit_asked: bool) -> Option<GuardWake> {
    match (released, quit_asked) {
        (true, _) => Some(GuardWake::Released),
        (false, true) => Some(GuardWake::QuitAsked),
        (false, false) => None,
    }
}

/// The guardian's host, destroyed on drop.
pub struct GuardianHost {
    host: Window,
    /// When the last quit request was taken from the queue.
    quit_asked_at: Cell<Option<Instant>>,
}

impl GuardianHost {
    /// Create the hidden host under the guardian's names.
    pub fn create() -> Result<GuardianHost, Error> {
        let host = host_window_of(&GUARDIAN)?;
        let message = released_message();
        if message != 0 {
            // SAFETY: a valid window owned by this thread; no change-filter
            // struct.
            unsafe {
                let _ = ChangeWindowMessageFilterEx(host.handle().hwnd(), message, MSGFLT_ALLOW, None);
            }
        }
        Ok(GuardianHost { host, quit_asked_at: Cell::new(None) })
    }

    /// How long ago a setup or the uninstaller last asked the guardian to
    /// quit, a request still queued counting from now.
    pub fn quit_asked_ago(&self) -> Option<Duration> {
        self.drain();
        self.quit_asked_at.get().map(|asked| asked.elapsed())
    }

    /// Wait for what the guardian acts on: `hexway`'s end, a release or a
    /// quit request posted to the host, the answer to `question` while one
    /// is shown, or the time `look_at` for the next look, when given.
    pub fn wait(&self, hexway: &WatchedHexway, question: Option<&HangQuestion>, look_at: Option<Instant>) -> GuardWake {
        let answer = question.and_then(HangQuestion::handle);
        let both = [hexway.handle(), answer.unwrap_or_default()];
        let handles = &both[..if answer.is_some() { 2 } else { 1 }];
        let queue = WAIT_OBJECT_0.0 + handles.len() as u32;
        loop {
            let limit = look_at.map_or(INFINITE, milliseconds_until);
            // SAFETY: handles `hexway` and `question` keep open for the wait,
            // and this thread's own queue.
            let woken = unsafe { MsgWaitForMultipleObjects(Some(handles), false, limit, QS_ALLINPUT) };
            if woken == WAIT_OBJECT_0 {
                return GuardWake::HexwayEnded;
            }
            if woken == WAIT_TIMEOUT {
                return GuardWake::LookDue;
            }
            if answer.is_some() && woken.0 == WAIT_OBJECT_0.0 + 1 {
                return GuardWake::Answered;
            }
            if woken.0 != queue {
                // A wait that fails can never see the end: the record decides.
                return GuardWake::HexwayEnded;
            }
            if let Some(wake) = self.drain() {
                return wake;
            }
        }
    }

    /// Take every message queued now, dispatching all but the guardian's
    /// own, and say which of those came.
    fn drain(&self) -> Option<GuardWake> {
        let host = self.host.handle().hwnd();
        let (mut released, mut quit_asked) = (false, false);
        let mut message = MSG::default();
        // SAFETY: retrieves this thread's messages; each other one goes to its
        // window's procedure as the message loop would send it.
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let own = message.hwnd == host;
                if own && matches_registered_message(message.message, released_message()) {
                    released = true;
                } else if own && is_quit_for_setup(message.message) {
                    quit_asked = true;
                    self.quit_asked_at.set(Some(Instant::now()));
                } else {
                    DispatchMessageW(&message);
                }
            }
        }
        wake_of(released, quit_asked)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GuardWake, GuardianHost, post_released, released_message, wake_of};
    use crate::platform::own_process;
    use crate::platform::guardian::WatchedHexway;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

    #[test]
    fn a_release_counts_before_a_quit_request_and_nothing_else_wakes_the_guardian() {
        assert_eq!(wake_of(true, true), Some(GuardWake::Released));
        assert_eq!(wake_of(true, false), Some(GuardWake::Released));
        assert_eq!(wake_of(false, true), Some(GuardWake::QuitAsked));
        assert_eq!(wake_of(false, false), None);
        assert_ne!(released_message(), 0);
    }

    #[test]
    fn the_host_wakes_for_a_release_and_a_quit_request_posted_to_it_and_for_the_next_look() {
        let host = GuardianHost::create().expect("a guardian host");
        let (id, started) = own_process();
        let watched = WatchedHexway::open(id, started).expect("this test process runs");
        let bits = host.host.handle().hwnd().0 as isize;
        assert!(post_released(bits));
        assert_eq!(host.wait(&watched, None, None), GuardWake::Released);
        let quit = crate::platform::quit_for_setup::quit_for_setup_message();
        // SAFETY: posts to a window this thread owns.
        unsafe { PostMessageW(Some(host.host.handle().hwnd()), quit, WPARAM(0), LPARAM(0)) }.expect("posted");
        assert_eq!(host.wait(&watched, None, None), GuardWake::QuitAsked);
        let due = std::time::Instant::now() + std::time::Duration::from_millis(20);
        assert_eq!(host.wait(&watched, None, Some(due)), GuardWake::LookDue, "nothing came before the look");
    }

    #[test]
    fn the_host_remembers_a_quit_request_whatever_woke_it() {
        let host = GuardianHost::create().expect("a guardian host");
        let (id, started) = own_process();
        let watched = WatchedHexway::open(id, started).expect("this test process runs");
        assert_eq!(host.quit_asked_ago(), None);
        let quit = crate::platform::quit_for_setup::quit_for_setup_message();
        let ask = || {
            // SAFETY: posts to a window this thread owns.
            unsafe { PostMessageW(Some(host.host.handle().hwnd()), quit, WPARAM(0), LPARAM(0)) }.expect("posted");
        };
        ask();
        assert!(post_released(host.host.handle().hwnd().0 as isize));
        assert_eq!(host.wait(&watched, None, None), GuardWake::Released, "a release counts first");
        let first = host.quit_asked_ago().expect("the request under it is kept");
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(host.quit_asked_ago().is_some_and(|ago| ago > first), "it ages");
        ask();
        assert!(host.quit_asked_ago().is_some_and(|ago| ago < std::time::Duration::from_millis(30)), "a queued one is new");
    }
}
