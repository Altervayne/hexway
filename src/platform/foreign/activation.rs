//! Acting on another process's window. Activation spends the right to the
//! foreground that the click being handled gave Hexway, so it runs in that
//! click's release handler; nothing here forces it (no thread input attached,
//! no keys synthesized). Windows hands the foreground to another process
//! asynchronously, so what is in front right after the call says nothing: the
//! call's own answer does, and a switch Windows refuses shows as the window's
//! flash, which the caller watches for. Minimize and close are posted, exactly
//! as the window's own buttons ask, and never wait on the app. Every act
//! checks first that the handle is still a window of the process it was seen
//! in.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, LPARAM, WIN32_ERROR, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, GetLastActivePopup, IsIconic, PostMessageW, SC_CLOSE, SC_MINIMIZE,
    SW_RESTORE, SetForegroundWindow, ShowWindowAsync, WM_NULL, WM_SYSCOMMAND,
};

// -- Crate Imports --
use super::foreign_window::{ForeignWindow, is_cloaked};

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
    // SAFETY: posts a restore to the window's own queue, so a hung app cannot
    // hold this thread, then asks for the foreground.
    let taken = unsafe {
        if IsIconic(handle).as_bool() {
            let _ = ShowWindowAsync(handle, SW_RESTORE);
        }
        let popup = GetLastActivePopup(handle);
        let target = if popup.0.is_null() { handle } else { popup };
        SetForegroundWindow(target).as_bool()
    };
    if taken {
        Activation::Activated
    } else {
        Activation::NotTaken
    }
}

/// Give the focus back to `window` when it is still there, not minimized and
/// on this desktop: a surface that took the focus closes without choosing a
/// window. Otherwise the focus stays where Windows puts it.
pub fn return_focus(window: ForeignWindow) {
    if !window.is_alive() || is_cloaked(window.handle()) {
        return;
    }
    // SAFETY: reads the window's state and asks for the foreground; nothing
    // waits on the window.
    unsafe {
        if !IsIconic(window.handle()).as_bool() {
            let _ = SetForegroundWindow(window.handle());
        }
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

// ############
// # Requests #
// ############

/// What a posted request did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostedRequest {
    Posted,
    /// A window of higher integrity, such as one run as administrator, refuses
    /// Hexway's messages.
    Refused,
    Gone,
}

/// Whether `window` takes Hexway's messages: a window of higher integrity,
/// such as one run as administrator, refuses them. Asked with a message that
/// does nothing, posted, so a hung window cannot hold the caller.
pub fn accepts_messages(window: ForeignWindow) -> bool {
    if !window.is_alive() {
        return true;
    }
    // SAFETY: posts `WM_NULL`, which every window ignores, and returns at once.
    let posted = unsafe { PostMessageW(Some(window.handle()), WM_NULL, WPARAM(0), LPARAM(0)) };
    // SAFETY: reads this thread's last error right after the post.
    !is_refusal(posted.is_ok(), unsafe { GetLastError() })
}

/// Whether a post that went (`posted`) or failed with `error` was refused by
/// a window of higher integrity.
fn is_refusal(posted: bool, error: WIN32_ERROR) -> bool {
    !posted && error == ERROR_ACCESS_DENIED
}

/// Ask `window` to minimize, as its own minimize button does.
pub fn request_minimize(window: ForeignWindow) -> PostedRequest {
    post_system_command(window, SC_MINIMIZE)
}

/// Ask `window` to close, as its own close button does. The app's own save
/// prompt is the guard.
pub fn request_close(window: ForeignWindow) -> PostedRequest {
    post_system_command(window, SC_CLOSE)
}

fn post_system_command(window: ForeignWindow, command: u32) -> PostedRequest {
    if !window.is_alive() {
        return PostedRequest::Gone;
    }
    // SAFETY: posts to the window's queue and returns at once.
    let posted = unsafe {
        PostMessageW(
            Some(window.handle()),
            WM_SYSCOMMAND,
            WPARAM(command as usize),
            LPARAM(0),
        )
    };
    match posted {
        Ok(()) => PostedRequest::Posted,
        // SAFETY: reads this thread's last error right after the failed post.
        Err(_) if is_refusal(false, unsafe { GetLastError() }) => PostedRequest::Refused,
        Err(_) => PostedRequest::Gone,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::is_refusal;
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, WIN32_ERROR,
    };

    #[test]
    fn only_a_post_denied_access_is_a_refusal() {
        assert!(is_refusal(false, ERROR_ACCESS_DENIED));
        assert!(!is_refusal(true, ERROR_ACCESS_DENIED));
        assert!(!is_refusal(false, ERROR_INVALID_WINDOW_HANDLE));
        assert!(!is_refusal(true, WIN32_ERROR(0)));
    }
}
