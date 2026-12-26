//! Acting on another process's window. Activation spends the right to the
//! foreground that the click being handled gave Hexway, so it runs in that
//! click's release handler; nothing here forces it (no thread input attached,
//! no keys synthesized). Windows hands the foreground to another process
//! asynchronously, so what is in front right after the call says nothing: the
//! call's own answer does, and a switch Windows refuses shows as the window's
//! flash, which the caller watches for. Every act checks first that the handle
//! is still a window of the process it was seen in. A window run as
//! administrator refuses some of Hexway's posted messages, so one of them is
//! told by a private registered message, and a restore it refuses has one
//! fallback (`restore_minimized`, `switch_back`). Minimize and close are in
//! `window_requests`.

// -- Std Imports --
use std::sync::OnceLock;

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, LPARAM, WIN32_ERROR, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, GetForegroundWindow, IsIconic, PostMessageW, RegisterWindowMessageW,
    SW_RESTORE, SetForegroundWindow, ShowWindowAsync, SwitchToThisWindow,
};
use windows::core::w;

// -- Crate Imports --
use super::foreign_window::{ForeignWindow, is_cloaked};
use super::window_dialogs::{dialog_of, window_to_front};
use super::window_requests::{PostedRequest, trace_call};
use crate::platform::tray::{trace_elevation_probe, trace_foreground_grant};

// ##############
// # Activation #
// ##############

/// What an activation did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    /// Windows took the switch: the window, or the dialog it has up, comes
    /// to the front.
    Activated,
    /// Windows did not take the switch at once. Whether it refused shows only
    /// as the window's flash.
    NotTaken,
    /// The window was minimized and runs as administrator, so Windows may
    /// have dropped its restore unseen: the caller looks again shortly
    /// (`taken` is the foreground answer, `switched` that the fallback already
    /// ran).
    Elevated { taken: bool, switched: bool },
    /// The handle no longer names the window it did.
    Gone,
}

/// Restore `window` if it is minimized and bring it to the front, its modal
/// dialog first when it has one up. Call only while handling the input that
/// grants the right.
pub fn bring_forward(window: ForeignWindow) -> Activation {
    if !window.is_alive() {
        return Activation::Gone;
    }
    let handle = window.handle();
    // SAFETY: reads the window's state.
    let minimized = unsafe { IsIconic(handle).as_bool() };
    let restoration = minimized.then(|| {
        // SAFETY: posts a restore to the window's own queue, so a hung app
        // cannot hold this thread.
        let posted = unsafe { ShowWindowAsync(handle, SW_RESTORE).as_bool() };
        // SAFETY: reads this thread's last error right after the call.
        let code = unsafe { GetLastError() };
        let elevated = !accepts_messages(window);
        if elevated {
            let request = if posted { PostedRequest::Posted } else { PostedRequest::Refused };
            trace_call(window, "ShowWindowAsync(SW_RESTORE)", request, code);
        }
        restore_minimized(posted, elevated, || switch_back(window))
    });
    // SAFETY: asks for the foreground; nothing waits on the window.
    let taken = unsafe { SetForegroundWindow(window_to_front(handle, minimized)).as_bool() };
    match restoration {
        Some(Restoration::Watch { switched }) => Activation::Elevated { taken, switched },
        _ if taken => Activation::Activated,
        _ => Activation::NotTaken,
    }
}

/// What a minimized window's restore leaves to look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Restoration {
    /// The window does not run as administrator: nothing more to do, whatever
    /// Windows answered.
    Plain,
    /// The window runs as administrator, so its restore is looked at again;
    /// `switched` says the fallback already ran.
    Watch { switched: bool },
}

/// What a restore leads to. `posted` says Windows took the restore and
/// `elevated` that the window runs as administrator. Only a restore Windows
/// refused for such a window runs `switch`, the fallback; a restore it took
/// may still be dropped unseen, so that window is looked at too.
fn restore_minimized(posted: bool, elevated: bool, switch: impl FnOnce()) -> Restoration {
    if !elevated {
        return Restoration::Plain;
    }
    if !posted {
        switch();
    }
    Restoration::Watch { switched: !posted }
}

/// Bring a minimized `window` back by switching to it from inside the window
/// manager, as Alt+Tab does. This is the only use of `SwitchToThisWindow` in
/// Hexway, and only as the fallback that restores a minimized window run as
/// administrator after the normal restore was refused or dropped; Hexway's own
/// focus and every other path keep to `SetForegroundWindow`. A window not
/// responding is left alone, since the call runs on the UI thread.
pub fn switch_back(window: ForeignWindow) {
    if !window.is_alive() {
        return;
    }
    switch_unless_hung(window.flags().hung, || {
        // SAFETY: switches to the window from inside the window manager and
        // returns at once.
        unsafe { SwitchToThisWindow(window.handle(), true) };
    });
}

/// Run `switch` unless the window is `hung`. A fallback skipped this way still
/// counts as tried (see `restore_minimized`), so the next look says the
/// restore is blocked.
fn switch_unless_hung(hung: bool, switch: impl FnOnce()) {
    if !hung {
        switch();
    }
}

/// Give the focus back to `window`, or to the dialog it has up, when it is
/// still there, not minimized and on this desktop: a surface that took the
/// focus closes without choosing a window. Otherwise the focus stays where
/// Windows puts it.
pub fn return_focus(window: ForeignWindow) {
    if !window.is_alive() || is_cloaked(window.handle()) {
        return;
    }
    // SAFETY: reads the window's state and asks for the foreground; nothing
    // waits on the window.
    unsafe {
        if !IsIconic(window.handle()).as_bool() {
            let _ = SetForegroundWindow(window_to_front(window.handle(), false));
        }
    }
}

/// Give the front back to the dialog that holds `window`, when a change of the
/// window's own state put the window itself in front of it.
pub fn refocus_dialog(window: ForeignWindow) {
    // SAFETY: reads which window is in front.
    let itself = unsafe { GetForegroundWindow() } == window.handle();
    if itself && dialog_of(window.handle()).is_some() {
        return_focus(window);
    }
}

/// Let `process_id` take the foreground, while Hexway holds the right: a
/// single-instance app handed a new-window launch may then bring its window
/// forward. Never granted to every process.
pub fn allow_foreground(process_id: u32) {
    // SAFETY: names one process; fails harmlessly when the right is gone.
    unsafe {
        let _ = AllowSetForegroundWindow(process_id);
    }
}

/// Let `process_id` take the foreground as `allow_foreground` does, and say in
/// the shell trace how it went: `role` is whose process it is and `program`
/// the file it runs. A process of higher integrity refuses the grant, and the
/// trace carries the system's error. Returns whether the grant was made.
pub(in crate::platform) fn grant_foreground(process_id: u32, role: &str, program: &str) -> bool {
    // SAFETY: names one process; fails harmlessly when the right is gone.
    let granted = unsafe { AllowSetForegroundWindow(process_id) };
    let error = granted.err().map(|error| win32_code(error.code().0 as u32));
    trace_foreground_grant(|| grant_line(process_id, role, program, error));
    error.is_none()
}

/// The Win32 error inside an `HRESULT` the windows crate built from one
/// (`0x8007xxxx`); any other value as it is.
fn win32_code(hresult: u32) -> u32 {
    if hresult >> 16 == 0x8007 { hresult & 0xFFFF } else { hresult }
}

/// The trace line for one grant: the process, whose it is, the file it runs,
/// and whether Windows took the grant. An address opened is not written,
/// whatever its scheme; one of the shell's own places names an app.
fn grant_line(process_id: u32, role: &str, program: &str, error: Option<u32>) -> String {
    let is_scheme = |scheme: &str| {
        let named = scheme.chars().all(|character| character.is_ascii_alphanumeric() || "+-.".contains(character));
        named && scheme.len() > 1 && !scheme.eq_ignore_ascii_case("shell")
    };
    let is_address = program.contains("://") || program.trim_start().split_once(':').is_some_and(|(scheme, _)| is_scheme(scheme));
    let file = if is_address { "address" } else { program.rsplit(['\\', '/']).next().unwrap_or(program) };
    match error {
        None => format!("{role} pid {process_id} ({file}): allowed"),
        Some(code) => format!("{role} pid {process_id} ({file}): refused, error {code}"),
    }
}

// ############
// # Requests #
// ############

/// Whether `window` takes Hexway's messages: a window of higher integrity,
/// such as one run as administrator, refuses them. Asked with a private
/// registered message, which Windows never lets through to a window of higher
/// integrity as it does a few of its own, posted, so a hung window cannot hold
/// the caller.
pub fn accepts_messages(window: ForeignWindow) -> bool {
    if !window.is_alive() {
        return true;
    }
    // SAFETY: posts a message no window knows, which its default procedure
    // ignores, and returns at once.
    let posted = unsafe {
        PostMessageW(Some(window.handle()), probe_message(), WPARAM(0), LPARAM(0))
    };
    // SAFETY: reads this thread's last error right after the post.
    probe_accepts(posted.map_err(|_| unsafe { GetLastError() }))
}

static PROBE_MESSAGE: OnceLock<u32> = OnceLock::new();

/// The private message the probe posts, registered once. A failed
/// registration (zero) posts `WM_NULL`, which does the same work less surely;
/// the trace says so the one time it happens.
fn probe_message() -> u32 {
    *PROBE_MESSAGE.get_or_init(|| {
        // SAFETY: registers (or looks up) a named message; the string is static.
        let registered = unsafe { RegisterWindowMessageW(w!("Hexway.ElevationProbe")) };
        if registered == 0 {
            // SAFETY: reads this thread's last error right after the failed call.
            let code = unsafe { GetLastError() }.0;
            trace_elevation_probe(|| format!("registering the probe message failed (win32 error 0x{code:08X}); posting WM_NULL instead"));
        }
        registered
    })
}

/// Whether the probe's post (`Ok`, or the error it failed with) shows a window
/// that takes Hexway's messages: only a refused access shows one that does
/// not.
fn probe_accepts(posted: Result<(), WIN32_ERROR>) -> bool {
    match posted {
        Ok(()) => true,
        Err(error) => !is_refusal(false, error),
    }
}

/// Whether a post that went (`posted`) or failed with `error` was refused by
/// a window of higher integrity.
pub(super) fn is_refusal(posted: bool, error: WIN32_ERROR) -> bool {
    !posted && error == ERROR_ACCESS_DENIED
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Restoration, grant_line, win32_code, is_refusal, probe_accepts, restore_minimized, switch_unless_hung};
    use std::cell::Cell;
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, WIN32_ERROR,
    };

    #[test]
    fn a_grant_error_is_the_win32_code_inside_the_hresult() {
        assert_eq!(win32_code(0x8007_0005), 5, "access denied");
        assert_eq!(win32_code(0x8000_4005), 0x8000_4005, "not a Win32 error");
    }

    #[test]
    fn a_grant_line_names_the_process_the_file_and_the_outcome() {
        let path = r"C:\Users\a\AppData\Local\Discord\app-1.0.9266\Discord.exe";
        assert_eq!(grant_line(42, "tray owner", path, None), "tray owner pid 42 (Discord.exe): allowed");
        assert_eq!(
            grant_line(42, "launched process", path, Some(5)),
            "launched process pid 42 (Discord.exe): refused, error 5"
        );
        for address in [
            "https://a.example/reset/secret", "HTTPS://a.example/secret", "mailto:a@b.example", "MAILTO:a@b.example", " MailTo:a@b.example?subject=x/y",
            "tel:+1555", "ms-settings:about", "FILE:///C:/secret.txt", "data:text/plain,secret",
        ] {
            assert_eq!(grant_line(42, "launched process", address, None), "launched process pid 42 (address): allowed", "{address}");
        }
        for (place, named) in [(r"shell:AppsFolder\Maker.App_1!App", "Maker.App_1!App"), (r"c:notes.txt", "c:notes.txt")] {
            assert_eq!(grant_line(42, "launched process", place, None), format!("launched process pid 42 ({named}): allowed"));
        }
    }

    #[test]
    fn the_probe_flags_a_window_only_when_access_is_denied() {
        assert!(!probe_accepts(Err(ERROR_ACCESS_DENIED)), "elevated");
        assert!(probe_accepts(Ok(())), "not elevated");
        assert!(probe_accepts(Err(ERROR_INVALID_WINDOW_HANDLE)), "another error");
        assert!(probe_accepts(Err(WIN32_ERROR(0))));
    }

    /// The restore's choice with a fake fallback: what it answered, and
    /// whether the fallback ran.
    fn restore(posted: bool, elevated: bool) -> (Restoration, bool) {
        let switched = Cell::new(false);
        let result = restore_minimized(posted, elevated, || switched.set(true));
        (result, switched.get())
    }

    #[test]
    fn a_window_not_elevated_is_never_switched_to_whatever_windows_answered() {
        assert_eq!(restore(true, false), (Restoration::Plain, false));
        assert_eq!(restore(false, false), (Restoration::Plain, false));
    }

    #[test]
    fn a_refused_restore_of_an_elevated_window_falls_back_and_is_looked_at_again() {
        assert_eq!(restore(false, true), (Restoration::Watch { switched: true }, true));
    }

    #[test]
    fn a_restore_windows_took_for_an_elevated_window_is_looked_at_without_the_fallback() {
        assert_eq!(restore(true, true), (Restoration::Watch { switched: false }, false));
    }

    #[test]
    fn the_fallback_skips_a_window_not_responding_and_still_counts_as_tried() {
        let ran = Cell::new(false);
        switch_unless_hung(false, || ran.set(true));
        assert!(ran.get(), "a responding window is switched to");
        ran.set(false);
        switch_unless_hung(true, || ran.set(true));
        assert!(!ran.get(), "a window not responding is left alone");
        let result = restore_minimized(false, true, || switch_unless_hung(true, || ran.set(true)));
        assert_eq!(result, Restoration::Watch { switched: true }, "the skipped fallback counts as tried");
        assert!(!ran.get());
    }

    #[test]
    fn only_a_post_denied_access_is_a_refusal() {
        assert!(is_refusal(false, ERROR_ACCESS_DENIED));
        assert!(!is_refusal(true, ERROR_ACCESS_DENIED));
        assert!(!is_refusal(false, ERROR_INVALID_WINDOW_HANDLE));
        assert!(!is_refusal(true, WIN32_ERROR(0)));
    }
}
